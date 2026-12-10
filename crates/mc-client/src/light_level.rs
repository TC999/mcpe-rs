//! 亮度计算（源 world/level/Level.cpp 的 getRawBrightness、dimension/Dimension.cpp 的 updateLightRamp）。
//! 对应 PORT-CLIENT-113：传播特例、边界钳制、亮度斜坡。

/// 源 DEPTH。
pub const DEPTH: i32 = 128;
/// 源 MAX_BRIGHTNESS。
pub const MAX_BRIGHTNESS: i32 = 15;
/// 源 Dimension::updateLightRamp 的环境光系数。
pub const AMBIENT_LIGHT: f32 = 0.05;

/// 源 updateLightRamp：((1-v)/(v*3+1))*(1-ambient) + ambient*3，其中 v = 1 - i/16。
pub fn brightness_ramp(i: usize) -> f32 {
    let v = 1.0 - i as f32 / 16.0;
    ((1.0 - v) / (v * 3.0 + 1.0)) * (1.0 - AMBIENT_LIGHT) + AMBIENT_LIGHT * 3.0
}

/// 源完整亮度斜坡表（16 项）。
pub fn brightness_ramp_table() -> [f32; 16] {
    let mut t = [0.0f32; 16];
    for (i, slot) in t.iter_mut().enumerate() {
        *slot = brightness_ramp(i);
    }
    t
}

/// 源 getRawBrightness 的传播特例：半砖/耕地取 (上, +X, -X, +Z, -Z) 五者最大。
pub fn propagate_max(up: i32, xp: i32, xm: i32, zp: i32, zm: i32) -> i32 {
    let mut br = up;
    if xp > br {
        br = xp;
    }
    if xm > br {
        br = xm;
    }
    if zp > br {
        br = zp;
    }
    if zm > br {
        br = zm;
    }
    br
}

/// 源 getRawBrightness 的 y 越界处理（y<0 → 0；y>=DEPTH → max(0, MAX - skyDarken)）。
pub fn raw_brightness_edge(y: i32, sky_darken: i32) -> Option<i32> {
    if y < 0 {
        return Some(0);
    }
    if y >= DEPTH {
        let br = MAX_BRIGHTNESS - sky_darken;
        return Some(if br < 0 { 0 } else { br });
    }
    None
}

/// 源 isDay。
pub fn is_day(sky_darken: i32) -> bool {
    sky_darken < 4
}
