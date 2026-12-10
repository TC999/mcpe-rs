//! FOV 修改器（源 client/player/LocalPlayer.cpp 的 getFieldOfViewModifier）。
//! 对应 PORT-CLIENT-047：飞行加速、行走速度缩放、拉弓缩放。

pub const DEFAULT_WALK_SPEED: f32 = 0.1;
pub const MAX_DRAW_DURATION: i32 = 20;

pub fn fov_modifier(
    flying: bool,
    walking_speed: f32,
    walking_modifier: f32,
    is_using_bow: bool,
    ticks_held: i32,
) -> f32 {
    let mut target = 1.0f32;
    if flying {
        target *= 1.1;
    }
    target *= (walking_speed * walking_modifier / DEFAULT_WALK_SPEED + 1.0) / 2.0;
    if is_using_bow {
        let mut scale = ticks_held as f32 / MAX_DRAW_DURATION as f32;
        if scale > 1.0 {
            scale = 1.0;
        } else {
            scale *= scale;
        }
        target *= 1.0 - scale * 0.15;
    }
    target
}
