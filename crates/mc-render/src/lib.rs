//! 渲染层：Tesselator / 区块网格 / 实体模型 / GUI 2D / wgpu 后端。
//! 对应源 `cpp/handheld/src/client/renderer`。

pub mod chunk_mesh;
pub mod frustum;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod tesselator;
pub mod texture;
pub mod tile_renderer;
