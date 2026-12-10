//! 梯子朝向几何（源 client/renderer/TileRenderer.cpp 的 tesselateLadderInWorld）。
//! 对应 PORT-CLIENT-084：4 个朝向的顶点坐标与 UV。

pub const LADDER_R: f32 = 0.05;

/// 一面梯子的 4 个顶点（相对方块坐标）。
pub fn ladder_quad(face: i32, x: f32, y: f32, z: f32) -> Option<[(f32, f32, f32); 4]> {
    let r = LADDER_R;
    let o = 0.0f32;
    match face {
        5 => Some([
            (x + r, y + 1.0 + o, z + 1.0 + o),
            (x + r, y + 0.0 - o, z + 1.0 + o),
            (x + r, y + 0.0 - o, z + 0.0 - o),
            (x + r, y + 1.0 + o, z + 0.0 - o),
        ]),
        4 => Some([
            (x + 1.0 - r, y + 0.0 - o, z + 1.0 + o),
            (x + 1.0 - r, y + 1.0 + o, z + 1.0 + o),
            (x + 1.0 - r, y + 1.0 + o, z + 0.0 - o),
            (x + 1.0 - r, y + 0.0 - o, z + 0.0 - o),
        ]),
        3 => Some([
            (x + 1.0 + o, y + 0.0 - o, z + r),
            (x + 1.0 + o, y + 1.0 + o, z + r),
            (x + 0.0 - o, y + 1.0 + o, z + r),
            (x + 0.0 - o, y + 0.0 - o, z + r),
        ]),
        2 => Some([
            (x + 1.0 + o, y + 1.0 + o, z + 1.0 - r),
            (x + 0.0 - o, y + 1.0 + o, z + 1.0 - r),
            (x + 0.0 - o, y + 0.0 - o, z + 1.0 - r),
            (x + 1.0 + o, y + 0.0 - o, z + 1.0 - r),
        ]),
        _ => None,
    }
}
