//! 玩家手持图标与行走摆动（源 world/entity/player/Player.cpp 的 getItemInHandIcon、aiStep）。
//! 对应 PORT-CLIENT-117：弓拉弦图标阈值链、bob/tilt 插值。

use mc_core::mth;

/// 源 BowItem::MAX_DRAW_DURATION。
pub const MAX_DRAW_DURATION: i32 = 20;

/// 源弓拉弦的三个图标编号：5 加 k 乘 16。
pub const BOW_ICON_FULL: i32 = 5 + 8 * 16;
pub const BOW_ICON_MID: i32 = 5 + 7 * 16;
pub const BOW_ICON_START: i32 = 5 + 6 * 16;

/// 源 getItemInHandIcon：拉满/过半/刚拉三档图标，否则原图标。
pub fn hand_icon(
    base_icon: i32,
    item_id: i32,
    bow_id: i32,
    use_item_active: bool,
    ticks_held: i32,
) -> i32 {
    if use_item_active && item_id == bow_id {
        if ticks_held >= MAX_DRAW_DURATION - 2 {
            return BOW_ICON_FULL;
        }
        if ticks_held > (2 * MAX_DRAW_DURATION) / 3 {
            return BOW_ICON_MID;
        }
        if ticks_held > 0 {
            return BOW_ICON_START;
        }
    }
    base_icon
}

/// 源 aiStep 的 bob/tilt 中间量。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WalkBob {
    pub target_bob: f32,
    pub target_tilt: f32,
}

/// 源 aiStep：tBob = sqrt(xd 平方 + zd 平方)（clamp 0.1，非地面/死亡归零）；
/// tTilt = atan(-yd 乘 0.2) 乘 15（地面/死亡归零）。
pub fn walk_targets(xd: f32, yd: f32, zd: f32, on_ground: bool, health: i32) -> WalkBob {
    let mut target_bob = mth::sqrt(xd * xd + zd * zd);
    let mut target_tilt = mth::atan(-yd * 0.2) * 15.0;
    if target_bob > 0.1 {
        target_bob = 0.1;
    }
    if !on_ground || health <= 0 {
        target_bob = 0.0;
    }
    if on_ground || health <= 0 {
        target_tilt = 0.0;
    }
    WalkBob {
        target_bob,
        target_tilt,
    }
}

/// 源 aiStep 的插值：bob += (target - bob) 乘 0.4；tilt += (target - tilt) 乘 0.8。
pub fn walk_interpolate(bob: f32, tilt: f32, t: &WalkBob) -> (f32, f32) {
    (
        bob + (t.target_bob - bob) * 0.4,
        tilt + (t.target_tilt - tilt) * 0.8,
    )
}
