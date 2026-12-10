//! 方块形状分发（源 client/renderer/TileRenderer.cpp 的 tesselateInWorld）。
//! 对应 PORT-CLIENT-080：12 种渲染形状映射到对应 tesselation 分支。

use crate::render_shape::*;

/// 源 tesselateInWorld 的分支目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TesselateKind {
    Block,
    Water,
    Cactus,
    Cross,
    Stem,
    Row,
    Torch,
    Ladder,
    Door,
    Stairs,
    Fence,
    FenceGate,
    None,
}

pub fn tesselate_kind(render_shape: i32) -> TesselateKind {
    match render_shape {
        SHAPE_BLOCK => TesselateKind::Block,
        SHAPE_WATER => TesselateKind::Water,
        SHAPE_CACTUS => TesselateKind::Cactus,
        SHAPE_CROSS_TEXTURE => TesselateKind::Cross,
        SHAPE_STEM => TesselateKind::Stem,
        SHAPE_ROWS => TesselateKind::Row,
        SHAPE_TORCH => TesselateKind::Torch,
        SHAPE_LADDER => TesselateKind::Ladder,
        SHAPE_DOOR => TesselateKind::Door,
        SHAPE_STAIRS => TesselateKind::Stairs,
        SHAPE_FENCE => TesselateKind::Fence,
        SHAPE_FENCE_GATE => TesselateKind::FenceGate,
        _ => TesselateKind::None,
    }
}
