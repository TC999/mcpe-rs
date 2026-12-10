//! 十字植物几何（源 client/renderer/TileRenderer.cpp 的 tesselateCrossInWorld）。
//! 对应 PORT-CLIENT-081：颜色分解、高草种子抖动。

/// 源颜色分解（int ARGB → 0..1 分量）。
pub fn decompose_color(col: i32) -> (f32, f32, f32) {
    let r = ((col >> 16) & 0xff) as f32 / 255.0;
    let g = ((col >> 8) & 0xff) as f32 / 255.0;
    let b = (col & 0xff) as f32 / 255.0;
    (r, g, b)
}

/// 源高草种子。源平台 long 为 32 位（Android），溢出回绕；Rust 用 i32 + wrapping。
pub fn tallgrass_seed(x: i32, y: i32, z: i32) -> i32 {
    let mut seed: i32 = x.wrapping_mul(3129871) ^ z.wrapping_mul(116129781) ^ y;
    seed = seed
        .wrapping_mul(seed)
        .wrapping_mul(42317861)
        .wrapping_add(seed.wrapping_mul(11));
    seed
}

/// 源高草位置抖动（相对 x/y/z 的增量）。
pub fn tallgrass_offset(seed: i32) -> (f32, f32, f32) {
    let dx = ((((seed >> 16) & 0xf) as f32 / 15.0) - 0.5) * 0.5;
    let dy = ((((seed >> 20) & 0xf) as f32 / 15.0) - 1.0) * 0.2;
    let dz = ((((seed >> 24) & 0xf) as f32 / 15.0) - 0.5) * 0.5;
    (dx, dy, dz)
}

/// 组合：高草的最终位置。
pub fn tallgrass_position(x: i32, y: i32, z: i32) -> (f32, f32, f32) {
    let seed = tallgrass_seed(x, y, z);
    let (dx, dy, dz) = tallgrass_offset(seed);
    (x as f32 + dx, y as f32 + dy, z as f32 + dz)
}
