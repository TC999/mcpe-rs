//! 床顶面 UV 旋转（源 client/renderer/TileRenderer.cpp 的 tesselateBedInWorld）。
//! 对应 PORT-CLIENT-098：4 方向按 90/180 度旋转 UV。

use crate::fence_gate::{DIRECTION_EAST, DIRECTION_NORTH, DIRECTION_SOUTH};

/// 床顶面 8 个 UV 分量。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BedTopUv {
    pub top_left_u: f32,
    pub top_right_u: f32,
    pub top_left_v: f32,
    pub top_right_v: f32,
    pub bottom_left_u: f32,
    pub bottom_right_u: f32,
    pub bottom_left_v: f32,
    pub bottom_right_v: f32,
}

/// 源 UV 基值：u0 = xt/256、u1 = (xt+16)/256、v0 = yt/256、v1 = (yt+16)/256。
pub fn bed_uv_base(tex: i32) -> (f32, f32, f32, f32) {
    let xt = (tex & 0xf) << 4;
    let yt = tex & 0xf0;
    let u0 = xt as f32 / 256.0;
    let u1 = (xt as f32 + 16.0) / 256.0;
    let v0 = yt as f32 / 256.0;
    let v1 = (yt as f32 + 16.0) / 256.0;
    (u0, u1, v0, v1)
}

/// 源按方向旋转 UV（默认 WEST 不旋转）。
pub fn bed_top_uv(tex: i32, direction: i32) -> BedTopUv {
    let (u0, u1, v0, v1) = bed_uv_base(tex);
    let mut t = BedTopUv {
        top_left_u: u0,
        top_right_u: u1,
        top_left_v: v0,
        top_right_v: v0,
        bottom_left_u: u0,
        bottom_right_u: u1,
        bottom_left_v: v1,
        bottom_right_v: v1,
    };

    if direction == DIRECTION_SOUTH {
        t.top_right_u = u0;
        t.top_left_v = v1;
        t.bottom_left_u = u1;
        t.bottom_right_v = v0;
    } else if direction == DIRECTION_NORTH {
        t.top_left_u = u1;
        t.top_right_v = v1;
        t.bottom_right_u = u0;
        t.bottom_left_v = v0;
    } else if direction == DIRECTION_EAST {
        // NORTH 的改动
        t.top_left_u = u1;
        t.top_right_v = v1;
        t.bottom_right_u = u0;
        t.bottom_left_v = v0;
        // 再叠加 SOUTH 的改动
        t.top_right_u = u0;
        t.top_left_v = v1;
        t.bottom_left_u = u1;
        t.bottom_right_v = v0;
    }
    t
}
