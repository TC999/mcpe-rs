//! 日循环时间与天空/云/雾色（源 world/level/Level.cpp、dimension/NormalDayCycleDimension.h、Dimension.cpp）。
//! 对应 PORT-CLIENT-100：时间插值、三种颜色的亮度上限差异。

use mc_core::mth;

/// 源 SharedConstants::TicksPerSecond(20) * 60 * 16。
pub const TICKS_PER_DAY: i64 = 19200;

/// 源 NormalDayCycleDimension::getTimeOfDay。
pub fn time_of_day(time: i64, a: f32) -> f32 {
    let day_step = (time % TICKS_PER_DAY) as i32;
    let mut td = (day_step as f32 + a) / TICKS_PER_DAY as f32 - 0.25;
    if td < 0.0 {
        td += 1.0;
    }
    if td > 1.0 {
        td -= 1.0;
    }
    let tdo = td;
    td = 1.0 - (mth::cos(td * std::f32::consts::PI) + 1.0) * 0.5;
    tdo + (td - tdo) / 3.0
}

/// 源三种颜色的亮度上限不同：天空 0.75、云 1.0、雾 1.0。
pub const SKY_BR_MAX: f32 = 0.75;
pub const CLOUD_BR_MAX: f32 = 1.0;
pub const FOG_BR_MAX: f32 = 1.0;

fn sky_brightness(td: f32, max: f32) -> f32 {
    let mut br = mth::cos(td * std::f32::consts::PI * 2.0) * 2.0 + 0.5;
    if br < 0.0 {
        br = 0.0;
    }
    if br > max {
        br = max;
    }
    br
}

fn rgb_factors(color: i32) -> (f32, f32, f32) {
    let r = ((color >> 16) & 0xff) as f32 / 255.0;
    let g = ((color >> 8) & 0xff) as f32 / 255.0;
    let b = (color & 0xff) as f32 / 255.0;
    (r, g, b)
}

/// 源 Level::getSkyColor：skyColor=0x3070ff，亮度上限 0.75。
pub fn sky_color(td: f32) -> (f32, f32, f32) {
    let br = sky_brightness(td, SKY_BR_MAX);
    let (r, g, b) = rgb_factors(0x3070ff);
    (r * br, g * br, b * br)
}

/// 源 Level::getCloudColor：cloudColor=0xffffff，亮度上限 1.0。
pub fn cloud_color(td: f32) -> (f32, f32, f32) {
    let br = sky_brightness(td, CLOUD_BR_MAX);
    let (r, g, b) = rgb_factors(0xffffff);
    (r * br, g * br, b * br)
}

/// 源 Dimension::getFogColor：fogColor=0x80daff，通道乘 br*0.94+0.06。
pub fn fog_color_dimension(td: f32) -> (f32, f32, f32) {
    let br = sky_brightness(td, FOG_BR_MAX);
    let (r, g, b) = rgb_factors(0x80daff);
    let k = br * 0.94 + 0.06;
    (r * k, g * k, b * k)
}
