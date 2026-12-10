//! 方块面亮度分级（源 client/renderer/TileRenderer.cpp 的 tesselateCactusInWorld 等）。
//! 对应 PORT-CLIENT-082：4 档面亮度系数与内缩常量。

/// 底面系数。
pub const FACE_DOWN: f32 = 0.5;
/// 顶面系数。
pub const FACE_UP: f32 = 1.0;
/// 南北面系数。
pub const FACE_Z: f32 = 0.8;
/// 东西面系数。
pub const FACE_X: f32 = 0.6;

/// 仙人掌等内缩方块的边缘缩进（1/16）。
pub const INSET: f32 = 1.0 / 16.0;

/// 按面档位给颜色与亮度着色（源 t.color(rN*br, gN*br, bN*br)）。
pub fn shade_face(rgb: (f32, f32, f32), face_factor: f32, brightness: f32) -> (f32, f32, f32) {
    (
        face_factor * rgb.0 * brightness,
        face_factor * rgb.1 * brightness,
        face_factor * rgb.2 * brightness,
    )
}

/// 面编号 → 亮度系数（0 底、1 顶、2/3 南北、4/5 东西）。
pub fn face_factor(face: i32) -> f32 {
    match face {
        0 => FACE_DOWN,
        1 => FACE_UP,
        2 | 3 => FACE_Z,
        4 | 5 => FACE_X,
        _ => FACE_UP,
    }
}
