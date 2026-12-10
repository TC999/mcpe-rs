//! 手持物品变换（源 client/renderer/ItemInHandRenderer.cpp 的 render）。
//! 对应 PORT-CLIENT-075：摆动参数、吃/喝分支、固定平移/旋转/缩放。

use mc_core::mth;

pub const FIXED_D: f32 = 0.8;
pub const FIXED_SCALE: f32 = 0.4;

/// 摆动参数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwingParams {
    pub swing: f32,
    pub sqrt_swing: f32,
    pub swing3: f32,
    pub swing1: f32,
    pub swing2: f32,
}

pub fn swing_params(attack_anim: f32, no_swing_animation: bool) -> SwingParams {
    let swing = if no_swing_animation { 0.0 } else { attack_anim };
    let sqrt_swing = mth::sqrt(swing);
    let pi = std::f32::consts::PI;
    SwingParams {
        swing,
        sqrt_swing,
        swing3: mth::sin(swing * swing * pi),
        swing1: mth::sin(swing * pi),
        swing2: mth::sin(sqrt_swing * pi),
    }
}

/// 非使用状态的摆动平移。
pub fn swing_translate(p: &SwingParams) -> (f32, f32, f32) {
    (
        -p.swing2 * 0.4,
        mth::sin(p.sqrt_swing * std::f32::consts::PI * 2.0) * 0.2,
        -p.swing1 * 0.2,
    )
}

/// 固定平移（含高度插值）。
pub fn fixed_translate(h: f32) -> (f32, f32, f32) {
    (
        0.7 * FIXED_D,
        -0.65 * FIXED_D - (1.0 - h) * 0.6,
        -0.9 * FIXED_D,
    )
}

/// 固定旋转（度）：(Y 45, Y -swing3*20, Z -swing2*20, X -swing2*80)。
pub fn fixed_rotations(p: &SwingParams) -> [f32; 4] {
    [45.0, -p.swing3 * 20.0, -p.swing2 * 20.0, -p.swing2 * 80.0]
}

/// 吃/喝分支的进度（t 与 is、iss）。
pub fn eat_drink_progress(use_duration_left: f32, a: f32, use_duration: f32) -> (f32, f32, f32) {
    let t = use_duration_left - a + 1.0;
    let use_progress = 1.0 - (t / use_duration);
    let mut is = 1.0 - use_progress;
    is = is * is * is;
    is = is * is * is;
    is = is * is * is;
    let iss = 1.0 - is;
    (t, is, iss)
}
