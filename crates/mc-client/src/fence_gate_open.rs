//! 栅栏门打开态分段（源 client/renderer/TileRenderer.cpp 的 tesselateFenceGateInWorld）。
//! 对应 PORT-CLIENT-096：4 个方向的打开态门板（2 边柱 + 6 段）。

use crate::fence_gate::{DIRECTION_EAST, DIRECTION_NORTH, DIRECTION_SOUTH, DIRECTION_WEST};
use crate::fence_gate_geom::{Shape6, H00, H01, H10, H11, H20, H21};

/// 源打开态的全部分段（2 边柱 + 6 块门板）。
pub fn fence_gate_open_segments(direction: i32) -> Vec<Shape6> {
    let mut out = Vec::with_capacity(8);

    // 边柱与关闭态相同
    if direction == DIRECTION_EAST || direction == DIRECTION_WEST {
        out.push((7.0 / 16.0, H20, 0.0, 9.0 / 16.0, H21, 2.0 / 16.0));
        out.push((7.0 / 16.0, H20, 14.0 / 16.0, 9.0 / 16.0, H21, H21));
    } else {
        out.push((0.0, H20, 7.0 / 16.0, 2.0 / 16.0, H21, 9.0 / 16.0));
        out.push((14.0 / 16.0, H20, 7.0 / 16.0, H21, H21, 9.0 / 16.0));
    }

    if direction == DIRECTION_EAST {
        let z00 = 0.0;
        let z01 = 2.0 / 16.0;
        let z10 = 14.0 / 16.0;
        let z11 = H21;
        let x0 = 9.0 / 16.0;
        let x1 = 13.0 / 16.0;
        let x2 = 15.0 / 16.0;
        out.push((x1, H00, z00, x2, H11, z01));
        out.push((x1, H00, z10, x2, H11, z11));
        out.push((x0, H00, z00, x1, H01, z01));
        out.push((x0, H00, z10, x1, H01, z11));
        out.push((x0, H10, z00, x1, H11, z01));
        out.push((x0, H10, z10, x1, H11, z11));
    } else if direction == DIRECTION_WEST {
        let z00 = 0.0;
        let z01 = 2.0 / 16.0;
        let z10 = 14.0 / 16.0;
        let z11 = H21;
        let x0 = 1.0 / 16.0;
        let x1 = 3.0 / 16.0;
        let x2 = 7.0 / 16.0;
        out.push((x0, H00, z00, x1, H11, z01));
        out.push((x0, H00, z10, x1, H11, z11));
        out.push((x1, H00, z00, x2, H01, z01));
        out.push((x1, H00, z10, x2, H01, z11));
        out.push((x1, H10, z00, x2, H11, z01));
        out.push((x1, H10, z10, x2, H11, z11));
    } else if direction == DIRECTION_SOUTH {
        let x00 = 0.0;
        let x01 = 2.0 / 16.0;
        let x10 = 14.0 / 16.0;
        let x11 = H21;
        let z0 = 9.0 / 16.0;
        let z1 = 13.0 / 16.0;
        let z2 = 15.0 / 16.0;
        out.push((x00, H00, z1, x01, H11, z2));
        out.push((x10, H00, z1, x11, H11, z2));
        out.push((x00, H00, z0, x01, H01, z1));
        out.push((x10, H00, z0, x11, H01, z1));
        out.push((x00, H10, z0, x01, H11, z1));
        out.push((x10, H10, z0, x11, H11, z1));
    } else if direction == DIRECTION_NORTH {
        let x00 = 0.0;
        let x01 = 2.0 / 16.0;
        let x10 = 14.0 / 16.0;
        let x11 = H21;
        let z0 = 1.0 / 16.0;
        let z1 = 3.0 / 16.0;
        let z2 = 7.0 / 16.0;
        out.push((x00, H00, z0, x01, H11, z1));
        out.push((x10, H00, z0, x11, H11, z1));
        out.push((x00, H00, z1, x01, H01, z2));
        out.push((x10, H00, z1, x11, H01, z2));
        out.push((x00, H10, z1, x01, H11, z2));
        out.push((x10, H10, z1, x11, H11, z2));
    }

    out
}
