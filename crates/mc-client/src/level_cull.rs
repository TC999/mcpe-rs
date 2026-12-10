//! 分块剔除调度与实体渲染过滤（源 `client/renderer/LevelRenderer.cpp`）。
//!
//! 对应 PORT-CLIENT-039：`cull` 的 `(i+cullStep)&15` 分块错开、`renderEntities` 的
//! 相机位置插值 / shouldRender+isVisible 过滤 / 第一人称跳过 / hasChunkAt 判定 / 渲染优先级排序。

use crate::entity_visibility::{should_render, Aabb};

/// 源 `Level::DEPTH`（世界高度 128）。
pub const DEPTH: i32 = 128;

/// 一个待渲染实体（源 `Entity` 的剔除相关字段）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityView {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_old: f32,
    pub y_old: f32,
    pub z_old: f32,
    pub bb: (f32, f32, f32, f32, f32, f32),
    pub view_scale: f32,
    /// 源 `entityRendererId`。
    pub renderer_id: i32,
    pub is_player: bool,
    pub sleeping: bool,
}

/// 源 `LevelRenderer::cull`（`:883-889`）：分块错开剔除。
/// 返回每个分块是否被剔除（`chunks[i]->cull` 的可见 chunk 数）。
pub fn cull_chunks(empty_flags: &[bool], visible_flags: &[bool], cull_step: i32) -> usize {
    let mut culled = 0;
    for (i, (empty, visible)) in empty_flags.iter().zip(visible_flags.iter()).enumerate() {
        if !*empty && (!visible || ((i as i32 + cull_step) & 15) == 0) {
            culled += 1;
        }
    }
    culled
}

/// 源 `Level::hasChunkAt`（`Level.cpp:532-535`）。`chunk_map` 为 `hasChunk(x>>4, z>>4)`。
pub fn has_chunk_at(x: i32, y: i32, z: i32, chunk_map: &[bool], map_width: i32) -> bool {
    if !(0..DEPTH).contains(&y) {
        return false;
    }
    let cx = x >> 4;
    let cz = z >> 4;
    (0..map_width).contains(&cx)
        && (0..map_width).contains(&cz)
        && chunk_map[cx as usize * map_width as usize + cz as usize]
}

/// 源 `LevelRenderer::renderEntities`（`:911-981`）的过滤与排序。
/// 返回 `(渲染实体下标, 跳过原因统计)`；`skip_first_person` 由 `thirdPersonView` 决定。
#[allow(clippy::too_many_arguments)]
pub fn select_render_entities(
    entities: &[EntityView],
    cam_x: f32,
    cam_y: f32,
    cam_z: f32,
    visible: &[bool],
    third_person: bool,
    camera_player_idx: Option<usize>, // 相机所属实体在列表中的下标（需为玩家）
    chunk_map: &[bool],
    map_width: i32,
) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, e) in entities.iter().enumerate() {
        // shouldRender + isVisible
        let bb = Aabb {
            x0: e.bb.0,
            y0: e.bb.1,
            z0: e.bb.2,
            x1: e.bb.3,
            y1: e.bb.4,
            z1: e.bb.5,
        };
        if !should_render(cam_x, cam_y, cam_z, e.x, e.y, e.z, &bb, e.view_scale) || !visible[i] {
            continue;
        }
        // 第一人称玩家跳过：相机玩家且视角=0 且是玩家且未睡觉
        if camera_player_idx == Some(i) && !third_person && e.is_player && !e.sleeping {
            continue;
        }
        // hasChunkAt
        if !has_chunk_at(
            e.x.floor() as i32,
            e.y.floor() as i32,
            e.z.floor() as i32,
            chunk_map,
            map_width,
        ) {
            continue;
        }
        out.push(i);
    }
    out
}

/// 源 `entityRenderPredicate`：按渲染器 id 升序。
pub fn render_sort(entities: &[EntityView], selected: &mut [usize]) {
    selected.sort_by_key(|&i| entities[i].renderer_id);
}
