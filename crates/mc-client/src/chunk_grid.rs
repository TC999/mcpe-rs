//! 区块范围与线性坐标（源 client/renderer/LevelRenderer.cpp 的 allChanged 段）。
//! 对应 PORT-CLIENT-103：视距上限、三轴区块数、线性坐标公式。

/// 源 CHUNK_SIZE（GFX_SMALLER_CHUNKS 未定义时为 16）。
pub const CHUNK_SIZE: i32 = 16;
/// 源世界高度。
pub const LEVEL_HEIGHT: i32 = 128;
/// 源视距上限。
pub const MAX_DIST: f32 = 400.0;

/// 区块网格维度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkGrid {
    pub x_chunks: i32,
    pub y_chunks: i32,
    pub z_chunks: i32,
    pub length: i32,
}

/// 源计算：dist 上限 400；x/z = dist/CHUNK_SIZE + 1；y = 128/CHUNK_SIZE。
pub fn chunk_grid(dist: f32) -> ChunkGrid {
    let mut d = dist;
    if d > MAX_DIST {
        d = MAX_DIST;
    }
    let x_chunks = (d / CHUNK_SIZE as f32) as i32 + 1;
    let y_chunks = LEVEL_HEIGHT / CHUNK_SIZE;
    let z_chunks = (d / CHUNK_SIZE as f32) as i32 + 1;
    ChunkGrid {
        x_chunks,
        y_chunks,
        z_chunks,
        length: x_chunks * y_chunks * z_chunks,
    }
}

/// 源 getLinearCoord：(z * yChunks + y) * xChunks + x。
pub fn linear_coord(grid: &ChunkGrid, x: i32, y: i32, z: i32) -> i32 {
    (z * grid.y_chunks + y) * grid.x_chunks + x
}
