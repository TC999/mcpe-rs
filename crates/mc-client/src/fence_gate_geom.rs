//! 栅栏门顶点分段（源 client/renderer/TileRenderer.cpp 的 tesselateFenceGateInWorld）。
//! 对应 PORT-CLIENT-095：边柱 + 关闭态门板（共 8 段）。

use crate::fence_gate::{DIRECTION_EAST, DIRECTION_WEST};

pub const H00: f32 = 6.0 / 16.0;
pub const H01: f32 = 9.0 / 16.0;
pub const H10: f32 = 12.0 / 16.0;
pub const H11: f32 = 15.0 / 16.0;
pub const H20: f32 = 5.0 / 16.0;
/// 源写 16/16（=1.0）。
pub const H21: f32 = 1.0;

pub type Shape6 = (f32, f32, f32, f32, f32, f32);

/// 源关闭态的全部分段（顺序即绘制顺序）：2 个边柱 + 6 块门板。
pub fn fence_gate_closed_segments(direction: i32) -> Vec<Shape6> {
    let mut out = Vec::with_capacity(8);

    // 边柱
    if direction == DIRECTION_EAST || direction == DIRECTION_WEST {
        let x0 = 7.0 / 16.0;
        let x1 = 9.0 / 16.0;
        out.push((x0, H20, 0.0, x1, H21, 2.0 / 16.0));
        out.push((x0, H20, 14.0 / 16.0, x1, H21, H21));
    } else {
        let z0 = 7.0 / 16.0;
        let z1 = 9.0 / 16.0;
        out.push((0.0, H20, z0, 2.0 / 16.0, H21, z1));
        out.push((14.0 / 16.0, H20, z0, H21, H21, z1));
    }

    // 关闭态门板
    if direction == DIRECTION_EAST || direction == DIRECTION_WEST {
        let x0 = 7.0 / 16.0;
        let x1 = 9.0 / 16.0;
        out.push((x0, H00, 6.0 / 16.0, x1, H11, 8.0 / 16.0));
        out.push((x0, H00, 8.0 / 16.0, x1, H11, 10.0 / 16.0));
        out.push((x0, H00, 10.0 / 16.0, x1, H01, 14.0 / 16.0));
        out.push((x0, H10, 10.0 / 16.0, x1, H11, 14.0 / 16.0));
        out.push((x0, H00, 2.0 / 16.0, x1, H01, 6.0 / 16.0));
        out.push((x0, H10, 2.0 / 16.0, x1, H11, 6.0 / 16.0));
    } else {
        let z0 = 7.0 / 16.0;
        let z1 = 9.0 / 16.0;
        out.push((6.0 / 16.0, H00, z0, 8.0 / 16.0, H11, z1));
        out.push((8.0 / 16.0, H00, z0, 10.0 / 16.0, H11, z1));
        out.push((10.0 / 16.0, H00, z0, 14.0 / 16.0, H01, z1));
        out.push((10.0 / 16.0, H10, z0, 14.0 / 16.0, H11, z1));
        out.push((2.0 / 16.0, H00, z0, 6.0 / 16.0, H01, z1));
        out.push((2.0 / 16.0, H10, z0, 6.0 / 16.0, H11, z1));
    }

    out
}
