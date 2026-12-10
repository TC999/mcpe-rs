//! 液体高度（源 world/level/tile/LiquidTile.h 的 getHeight）。
//! 对应 PORT-CLIENT-067：按深度计算液体面高度。

pub fn liquid_height(d: i32) -> f32 {
    let mut d = d;
    if d >= 8 {
        d = 0;
    }
    (d + 1) as f32 / 9.0
}
