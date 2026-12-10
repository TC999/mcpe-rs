//! 弓瞄准与空手变换（源 client/renderer/ItemInHandRenderer.cpp 的 render）。
//! 对应 PORT-CLIENT-076：弓的 pow 公式与抖动、空手的摆动/固定变换（系数与持物不同）。

use mc_core::mth;

pub const MAX_DRAW_DURATION: f32 = 20.0;

/// 弓的瞄准进度（源 pow）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BowAim {
    pub time_held: f32,
    /// clamp 后的 pow。
    pub pow: f32,
    /// sin 抖动 y。
    pub jitter_y: f32,
    /// z 平移。
    pub translate_z: f32,
    /// y 缩放。
    pub scale_y: f32,
}

pub fn bow_aim(use_duration: f32, use_item_duration: f32, a: f32) -> BowAim {
    let time_held = use_duration - (use_item_duration - a + 1.0);
    let mut pow = time_held / MAX_DRAW_DURATION;
    pow = (pow * pow + pow * 2.0) / 3.0;
    if pow > 1.0 {
        pow = 1.0;
    }
    let jitter_y = if pow > 0.1 {
        mth::sin((time_held - 0.1) * 1.3) * 0.01 * (pow - 0.1)
    } else {
        0.0
    };
    BowAim {
        time_held,
        pow,
        jitter_y,
        translate_z: pow * 0.1,
        scale_y: 1.0 + pow * 0.2,
    }
}

/// 空手变换（item == null 分支）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmptyHandTransform {
    /// 摆动平移。
    pub swing_translate: (f32, f32, f32),
    /// 固定平移。
    pub fixed_translate: (f32, f32, f32),
    /// 旋转（度）：(Y 45, Y swing2*70, Z -swing3*20)。
    pub rotations: [f32; 3],
}

pub fn empty_hand_transform(attack_anim: f32, h: f32) -> EmptyHandTransform {
    let swing = attack_anim;
    let sqrt_swing = mth::sqrt(swing);
    let pi = std::f32::consts::PI;
    let swing3 = mth::sin(swing * swing * pi);
    let swing1 = mth::sin(swing * pi);
    let swing2 = mth::sin(sqrt_swing * pi);
    let d = 0.8f32;
    EmptyHandTransform {
        swing_translate: (
            -swing2 * 0.3,
            mth::sin(sqrt_swing * pi * 2.0) * 0.4,
            -swing1 * 0.4,
        ),
        fixed_translate: (0.8 * d, -0.75 * d - (1.0 - h) * 0.6, -0.9 * d),
        rotations: [45.0, swing2 * 70.0, -swing3 * 20.0],
    }
}
