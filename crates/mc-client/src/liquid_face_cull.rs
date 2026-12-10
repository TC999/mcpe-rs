//! 液体面剔除（源 world/level/tile/LiquidTile.h 的 shouldRenderFace 覆盖）。
//! 对应 PORT-CLIENT-069：同材质/冰面剔除、顶面强制渲染、其余走基类。

use crate::face_cull::{should_render_face, FaceQuery};

/// 相邻材质：None 表示非液体非冰。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeighborMaterial {
    Same,
    Ice,
    Other,
}

pub fn liquid_should_render_face(q: &FaceQuery, material: NeighborMaterial, face: i32) -> bool {
    if material == NeighborMaterial::Same {
        return false;
    }
    if material == NeighborMaterial::Ice {
        return false;
    }
    if face == 1 {
        return true;
    }
    should_render_face(q, face)
}
