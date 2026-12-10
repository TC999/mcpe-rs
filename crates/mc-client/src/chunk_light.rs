//! 区块原始亮度（源 world/level/chunk/LevelChunk.cpp 的 getRawBrightness）。
//! 对应 PORT-CLIENT-114：天空光减阻尼、与方块光取大、不钳制负值。

/// 源 getRawBrightness 的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawBrightness {
    pub light: i32,
    /// 源副作用：skyLight > 0 时置 touchedSky。
    pub touched_sky: bool,
}

/// 源 getRawBrightness：light = skyLight - skyDampen；若 blockLight 更大则用它。
///
/// 注意：源**不钳制负值**（skyLight=0 且 dampen>0 时可能返回负数）。
pub fn raw_brightness(sky_light: i32, block_light: i32, sky_dampen: i32) -> RawBrightness {
    let mut light = sky_light;
    let touched_sky = light > 0;
    light -= sky_dampen;
    if block_light > light {
        light = block_light;
    }
    RawBrightness { light, touched_sky }
}

/// 源 isSkyLit。
pub fn is_sky_lit(sky_light: i32, y: i32) -> bool {
    sky_light >= 15 || y >= 128
}
