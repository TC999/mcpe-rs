//! 区块网格构建（源 `client/renderer/Chunk.cpp:69-185`）。
//!
//! # 范围
//!
//! 遍历区块内所有方块，按渲染层分组，调用 `TileRenderer` 累积顶点。
//! 所有 GPU 调用（`glNewList` / VBO 上传）不在本模块，
//! `rebuild_chunk` 只返回每层的顶点数组。
//!
//! # 四个关键点
//!
//! 1. **遍历顺序是 y → z → x**（最外层 y），决定顶点在缓冲区中的排列
//! 2. **`started` 与 `rendered` 是两个独立标志**
//! 3. **`renderLayer > l` 只标记不渲染**，`== l` 才渲染，`< l` 忽略
//! 4. **`offset(-x,-y,-z)` 归一化到区块局部坐标**，结束必须复位

use crate::tesselator::{Mode, Tesselator, Vertex};
use crate::tile_renderer::BlockFace;

/// 渲染层（源 `Tile::RENDERLAYER_*`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MeshLayer {
    /// 源 `RENDERLAYER_OPAQUE = 0`：不透明。
    Opaque = 0,
    /// 源 `RENDERLAYER_ALPHATEST = 1`：alpha 测试（树叶/玻璃/火把等）。
    AlphaTest = 1,
    /// 源 `RENDERLAYER_BLEND = 2`：混合（水/半透明）。
    Blend = 2,
}

impl MeshLayer {
    /// 源 `Chunk::NumLayers = 3`。
    pub const COUNT: usize = 3;

    pub const ALL: [MeshLayer; 3] = [MeshLayer::Opaque, MeshLayer::AlphaTest, MeshLayer::Blend];

    pub fn as_usize(self) -> usize {
        self as usize
    }
}

/// 区块网格：每层一个顶点数组。
///
/// 源 `Chunk::renderChunk[NumLayers]` 只存 VBO id 与顶点数，
/// 本实现直接持有顶点数组，由 wgpu 后端上传。
#[derive(Debug, Clone, Default)]
pub struct ChunkMesh {
    layers: [Vec<Vertex>; MeshLayer::COUNT],
    /// 源 `Chunk::empty[NumLayers]`：true 表示该层无内容。
    empty: [bool; MeshLayer::COUNT],
    /// 源 `Chunk::_empty`：三层聚合。
    all_empty: bool,
}

impl ChunkMesh {
    pub fn layer(&self, layer: MeshLayer) -> &[Vertex] {
        &self.layers[layer.as_usize()]
    }

    /// 源 `Chunk::empty[layer]`。
    pub fn is_empty(&self, layer: MeshLayer) -> bool {
        self.empty[layer.as_usize()]
    }

    /// 源 `Chunk::_empty`。
    pub fn all_empty(&self) -> bool {
        self.all_empty
    }

    /// 总顶点数（三层之和）。
    pub fn total_vertices(&self) -> usize {
        self.layers.iter().map(|v| v.len()).sum()
    }
}

/// 区块构建所需的方块查询接口。
pub trait ChunkLevel {
    /// 方块 id（0 = 空气）。
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8;

    /// 源 `Tile::getRenderLayer()`。
    fn get_render_layer(&self, tile_id: u8) -> MeshLayer;

    /// 调用 `TileRenderer::tesselateInWorld`，返回是否有面被渲染。
    fn tesselate(&self, tess: &mut Tesselator, tile_id: u8, x: i32, y: i32, z: i32) -> bool;

    /// 源 `Tile::getTexture(level, x, y, z, face)`。
    fn get_texture(&self, tile_id: u8, x: i32, y: i32, z: i32, face: BlockFace) -> i32;
}

/// 源 `Chunk::rebuild`（`Chunk.cpp:69-185`）的纯数据部分。
///
/// # 参数
///
/// - `origin`：区块原点 `(x, y, z)`（源 `Chunk::x/y/z`）
/// - `size`：区块尺寸 `(xs, ys, zs)`
///
/// # 遍历顺序
///
/// **y → z → x**（最外层 y）。这决定顶点在缓冲区中的排列顺序，
/// 写成其他顺序会让顶点顺序全乱——但视觉上完全相同，只有逐位对拍能发现。
///
/// # 三层调度
///
/// 初始只启用 OPAQUE 层（源 `doRenderLayer[3] = {true, false, false}`）。
/// 遍历中遇到更高层的方块时动态启用。
pub fn rebuild_chunk<L: ChunkLevel + ?Sized>(
    level: &L,
    origin: (i32, i32, i32),
    size: (i32, i32, i32),
) -> ChunkMesh {
    let (x0, y0, z0) = origin;
    let (xs, ys, zs) = size;
    let x1 = x0 + xs;
    let y1 = y0 + ys;
    let z1 = z0 + zs;

    // 源：重建前把所有层置为 empty
    let mut mesh = ChunkMesh {
        layers: Default::default(),
        empty: [true; MeshLayer::COUNT],
        all_empty: true,
    };

    // 源：doRenderLayer[NumLayers] = {true, false, false}
    let mut do_render_layer = [false; MeshLayer::COUNT];
    do_render_layer[MeshLayer::Opaque.as_usize()] = true;

    for l in 0..MeshLayer::COUNT {
        if !do_render_layer[l] {
            continue;
        }

        let mut render_next_layer = false;
        let mut rendered = false;
        let mut started = false;

        let mut tess = Tesselator::new();

        // 源：for (y) for (z) for (x)
        for y in y0..y1 {
            for z in z0..z1 {
                for x in x0..x1 {
                    let tile_id = level.get_tile(x, y, z);
                    if tile_id == 0 {
                        continue;
                    }

                    if !started {
                        started = true;
                        tess.begin(Mode::Quads);
                        // 源：t.offset(-this->x, -this->y, -this->z)
                        tess.offset(-(x0 as f32), -(y0 as f32), -(z0 as f32));
                    }

                    let render_layer = level.get_render_layer(tile_id);
                    let layer_idx = render_layer.as_usize();

                    if layer_idx > l {
                        // 更高层：只标记，不渲染
                        render_next_layer = true;
                        do_render_layer[layer_idx] = true;
                    } else if layer_idx == l {
                        rendered |= level.tesselate(&mut tess, tile_id, x, y, z);
                    }
                    // layer_idx < l：本层忽略
                }
            }
        }

        if started {
            // 源：t.end(false, -1); t.offset(0, 0, 0);
            mesh.layers[l] = tess.end();
        } else {
            // 源：若未 begin 则 rendered 强制为 false
            rendered = false;
        }

        if rendered {
            mesh.empty[l] = false;
            mesh.all_empty = false;
        }

        if !render_next_layer {
            break;
        }
    }

    mesh
}
