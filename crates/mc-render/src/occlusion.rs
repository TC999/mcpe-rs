//! 遮挡查询与区块渲染统计（源 `cpp/handheld/src/client/renderer/LevelRenderer.cpp`）。
//!
//! 对应 PORT-RENDER-016：`LevelRenderer::render`（`:337-417`）中的遮挡查询选择逻辑，
//! 以及 `renderChunks`（`:537-580`）的统计与提交。
//!
//! # 范围
//!
//! - 首帧固定 `occlusion_visible = true` 的前 16 个区块（`:341-343`）
//! - 倍增批次 `to *= 2` 的循环（`:347-408`），含 `ticks % frequency == i % frequency` 节流
//! - 每批次前的 `renderBB()` 事件（`Chunk::renderBB` 源为空实现，本实现只记录平移增量）
//! - `empty → visible=false`、`!visible → occlusion_visible=true` 的状态迁移
//! - `renderChunks` 的 5 类计数与提交列表
//!
//! # 不在本卡
//!
//! - 距离排序（PORT-RENDER-012 的 `DistanceChunkSorter`，输入即为已排序列表）
//! - `glGetQueryObject` 异步结果回读（源 `checkQueryResults` 已注释掉）
//! - 真实 GPU 查询对象

use mc_core::mth;

/// 源 `Chunk`（`Chunk.h:15-72`）中与遮挡查询/统计相关的状态。
#[derive(Debug, Clone, PartialEq)]
pub struct OqChunk {
    /// 区块原点（源 `Chunk::x/y/z`；`renderBB` 的平移基于它）。
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// 源 `empty[NumLayers]`（NumLayers = 3）。
    pub empty: [bool; 3],
    /// 源 `Chunk::isEmpty()` = `compiled && _empty`。
    pub is_empty: bool,
    /// 源 `Chunk::visible`（视锥剔除结果）。
    pub visible: bool,
    /// 源 `Chunk::occlusion_visible`。
    pub occlusion_visible: bool,
    /// 源 `Chunk::occlusion_querying`（上一帧已发查询，结果未回读时保持 true）。
    pub occlusion_querying: bool,
    /// 源 `Chunk::distanceToSqr(player)`（由调用方按 PORT-RENDER-012 公式预计算）。
    pub distance_sqr: f32,
}

/// 一次 `renderBB()` 事件（源 `:394`）。
#[derive(Debug, Clone, PartialEq)]
pub struct QueryEvent {
    pub index: usize,
    /// 相对上一次平移的增量（源 `xdd/ydd/zdd`）；三者全 0 时不发平移。
    pub dx: f32,
    pub dy: f32,
    pub dz: f32,
    pub applied: bool,
}

/// 一次 `renderChunks(from, to, ...)` 的产出。
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    pub from: usize,
    pub to: usize,
    pub count: i32,
    /// 实际提交渲染的区块下标（源 `_renderChunks.push_back`）。
    pub rendered: Vec<usize>,
}

/// 源 `LevelRenderer` 的 5 个统计量（仅 `layer == 0` 时累计）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    pub total: i32,
    pub offscreen: i32,
    pub occluded: i32,
    pub rendered: i32,
    pub empty: i32,
}

/// 一帧的输入参数（源 `render` 的实参 + `mc->options`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameParams {
    pub occlusion_check: bool,
    pub anaglyph3d: bool,
    pub layer: usize,
    /// 源 `ticks`（用于 `ticks % frequency` 节流）。
    pub ticks: i32,
    /// 玩家插值位置 `(xOff, yOff, zOff)`（`renderBB` 平移的参考点）。
    pub player_render: [f32; 3],
}

impl Default for FrameParams {
    fn default() -> Self {
        FrameParams {
            occlusion_check: true,
            anaglyph3d: false,
            layer: 0,
            ticks: 0,
            player_render: [0.0, 0.0, 0.0],
        }
    }
}

/// 一帧的完整轨迹。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameTrace {
    pub counters: Counters,
    /// 源 `render()` 的返回值（本帧提交的区块数）。
    pub count: i32,
    pub events: Vec<QueryEvent>,
    pub batches: Vec<Batch>,
}

fn render_chunks(
    chunks: &[OqChunk],
    from: usize,
    to: usize,
    p: &FrameParams,
    counters: &mut Counters,
) -> (i32, Vec<usize>) {
    let mut count = 0;
    let mut rendered = Vec::new();
    let end = to.min(chunks.len());
    for (i, c) in chunks.iter().enumerate().take(end).skip(from) {
        if p.layer == 0 {
            counters.total += 1;
            if c.empty[p.layer] {
                counters.empty += 1;
            } else if !c.visible {
                counters.offscreen += 1;
            } else if p.occlusion_check && !c.occlusion_visible {
                counters.occluded += 1;
            } else {
                counters.rendered += 1;
            }
        }
        // 源 `getList(layer) >= 0` ⟺ `visible && !empty[layer]`（`Chunk.cpp:213-218`）。
        if !c.empty[p.layer] && c.visible && c.occlusion_visible {
            rendered.push(i);
            count += 1;
        }
    }
    (count, rendered)
}

/// 源 `LevelRenderer::render` 的区块段（`:311-417`）。
///
/// `chunks` 必须已按 `DistanceChunkSorter` 排序（PORT-RENDER-012）。
pub fn render_frame(chunks: &mut [OqChunk], p: &FrameParams) -> FrameTrace {
    let mut trace = FrameTrace::default();
    let len = chunks.len();
    let mut counters = Counters::default();

    if p.occlusion_check && !p.anaglyph3d && p.layer == 0 {
        let mut from = 0usize;
        let mut to = 16usize.min(len);
        for c in chunks.iter_mut().take(to) {
            c.occlusion_visible = true;
        }
        let (c0, r0) = render_chunks(chunks, 0, to, p, &mut counters);
        trace.count += c0;
        trace.batches.push(Batch {
            from,
            to,
            count: c0,
            rendered: r0,
        });

        loop {
            from = to;
            to *= 2;
            if to > len {
                to = len;
            }

            let mut xo = 0.0f32;
            let mut yo = 0.0f32;
            let mut zo = 0.0f32;
            let end = to.min(len);
            for (i, c) in chunks.iter_mut().enumerate().take(end).skip(from) {
                if c.is_empty {
                    c.visible = false;
                    continue;
                }
                if !c.visible {
                    c.occlusion_visible = true;
                }
                if c.visible && !c.occlusion_querying {
                    let dist = mth::sqrt(c.distance_sqr);
                    let frequency = (1.0f32 + dist / 128.0f32) as i32;
                    if p.ticks % frequency == (i as i32) % frequency {
                        let xt = c.x as f32 - p.player_render[0];
                        let yt = c.y as f32 - p.player_render[1];
                        let zt = c.z as f32 - p.player_render[2];
                        let xdd = xt - xo;
                        let ydd = yt - yo;
                        let zdd = zt - zo;
                        let applied = xdd != 0.0 || ydd != 0.0 || zdd != 0.0;
                        if applied {
                            xo += xdd;
                            yo += ydd;
                            zo += zdd;
                        }
                        trace.events.push(QueryEvent {
                            index: i,
                            dx: xdd,
                            dy: ydd,
                            dz: zdd,
                            applied,
                        });
                        c.occlusion_querying = true;
                    }
                }
            }

            let (cn, rn) = render_chunks(chunks, from, to, p, &mut counters);
            trace.count += cn;
            trace.batches.push(Batch {
                from,
                to,
                count: cn,
                rendered: rn,
            });

            if to >= len {
                break;
            }
        }
    } else {
        let (cn, rn) = render_chunks(chunks, 0, len, p, &mut counters);
        trace.count = cn;
        trace.batches.push(Batch {
            from: 0,
            to: len,
            count: cn,
            rendered: rn,
        });
    }

    trace.counters = counters;
    trace
}
