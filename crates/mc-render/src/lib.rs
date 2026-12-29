//! 渲染层：Tesselator / 区块网格 / 实体模型 / GUI 2D / wgpu 后端。
//! 对应源 `cpp/handheld/src/client/renderer`。

pub mod chunk_mesh;
pub mod entity_model;
pub mod entity_render;
pub mod entity_special_render;
pub mod frustum;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod model;
pub mod model_bake;
pub mod occlusion;
pub mod sky_clouds;
pub mod tesselator;
pub mod texture;
pub mod tile_renderer;
pub mod transform;
