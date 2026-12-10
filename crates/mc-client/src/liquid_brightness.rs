//! 液体亮度（源 world/level/tile/LiquidTile.h 的 getBrightness）。
//! 对应 PORT-CLIENT-072：取本站与上方亮度的较大值。

pub fn liquid_brightness(brightness_here: f32, brightness_above: f32) -> f32 {
    if brightness_here > brightness_above {
        brightness_here
    } else {
        brightness_above
    }
}
