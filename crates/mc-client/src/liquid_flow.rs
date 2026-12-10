//! 液体流动向量（源 world/level/tile/LiquidTile.h 的 getFlow）。
//! 对应 PORT-CLIENT-065：4 方向流动求和、下落加速、归一化。

/// 源 getRenderedDepth 的返回值：-1 表示无液体，>=0 表示深度。
/// 4 方向传入 (left, front, right, back) 的深度。
pub fn liquid_flow(
    mid: i32,
    depths: [i32; 4],
    below_depths: [Option<i32>; 4],
    blocks_motion: [bool; 4],
    data_ge8: bool,
    any_render_face: bool,
) -> (f32, f32, f32) {
    let mut fx = 0.0f32;
    let mut fy = 0.0f32;
    let mut fz = 0.0f32;
    let dirs = [(-1, 0, 0), (0, 0, -1), (1, 0, 0), (0, 0, 1)];
    for d in 0..4 {
        let (dx, dy, dz) = dirs[d];
        let t = depths[d];
        if t < 0 {
            if !blocks_motion[d] {
                if let Some(bt) = below_depths[d] {
                    if bt >= 0 {
                        let dir = bt - (mid - 8);
                        fx += (dx * dir) as f32;
                        fy += (dy * dir) as f32;
                        fz += (dz * dir) as f32;
                    }
                }
            }
        } else if t >= 0 {
            let dir = t - mid;
            fx += (dx * dir) as f32;
            fy += (dy * dir) as f32;
            fz += (dz * dir) as f32;
        }
    }
    if data_ge8 && any_render_face {
        let (nx, ny, nz) = normalize(fx, fy, fz);
        fx = nx;
        fy = ny - 6.0;
        fz = nz;
    }
    normalize(fx, fy, fz)
}

fn normalize(x: f32, y: f32, z: f32) -> (f32, f32, f32) {
    let len = (x * x + y * y + z * z).sqrt();
    if len > 0.0 {
        (x / len, y / len, z / len)
    } else {
        (x, y, z)
    }
}
