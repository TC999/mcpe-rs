//! flat 物品几何与摆放（源 client/renderer/ItemInHandRenderer.cpp 的 renderItem）。
//! 对应 PORT-CLIENT-078：前后顶点、4 边框循环参数、flat 摆放变换。

pub const FLAT_THICKNESS: f32 = 1.0 / 16.0;
pub const BORDER_SEGMENTS: i32 = 16;

/// flat 物品的前后两侧顶点（r 为宽度，通常 1.0）。
pub fn flat_item_faces(r: f32) -> [[(f32, f32, f32); 4]; 2] {
    let dd = 0.0 - FLAT_THICKNESS;
    [
        [
            (0.0, 0.0, 0.0),
            (r, 0.0, 0.0),
            (r, 1.0, 0.0),
            (0.0, 1.0, 0.0),
        ],
        [(0.0, 1.0, dd), (r, 1.0, dd), (r, 0.0, dd), (0.0, 0.0, dd)],
    ]
}

/// 边框第 i 段（左侧 x 或上侧 y 的增量）。
pub fn border_p(i: i32) -> f32 {
    i as f32 / BORDER_SEGMENTS as f32
}

/// 左侧边框第 i 段的 x 坐标。
pub fn border_left_x(r: f32, i: i32) -> f32 {
    r * border_p(i)
}

/// 右侧边框第 i 段的 x 坐标（多 1/16）。
pub fn border_right_x(r: f32, i: i32) -> f32 {
    r * border_p(i) + 1.0 / 16.0
}

/// 上/下边框第 i 段的 y 坐标。
pub fn border_y(r: f32, i: i32) -> f32 {
    r * border_p(i)
}

/// 上边框的 y（多 1/16）。
pub fn border_y_plus(r: f32, i: i32) -> f32 {
    r * border_p(i) + 1.0 / 16.0
}

/// 水平边框 UV（u0 + (u1-u0)*p - 0.5/256）。
pub fn border_uv_u(u0: f32, u1: f32, i: i32) -> f32 {
    u0 + (u1 - u0) * border_p(i) - 0.5 / 256.0
}

/// 垂直边框 UV（v1 + (v0-v1)*p - 0.5/256）。
pub fn border_uv_v(v0: f32, v1: f32, i: i32) -> f32 {
    v1 + (v0 - v1) * border_p(i) - 0.5 / 256.0
}

/// flat 摆放变换参数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatPlacement {
    pub translate1: (f32, f32, f32),
    pub scale: f32,
    /// 绕 Y 旋转（度）。
    pub rotate_y: f32,
    /// 绕 Z 旋转（度）。
    pub rotate_z: f32,
    pub translate2: (f32, f32, f32),
}

pub fn flat_placement() -> FlatPlacement {
    FlatPlacement {
        translate1: (-0.0, -0.3, 0.0),
        scale: 1.5,
        rotate_y: 50.0,
        rotate_z: 45.0 + 290.0,
        translate2: (-15.0 / 16.0, -1.0 / 16.0, 0.0),
    }
}
