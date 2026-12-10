//! 相机（源 `client/renderer/GameRenderer.cpp` 的视图部分）。
//!
//! 对应 PORT-CLIENT-005：`getFov` / `bobView` / `bobHurt` 与 `moveCameraToPlayer` 的
//! **第一人称**分支（睡眠/第三人称分支依赖 Level 遮挡裁剪，另行成卡）。

use mc_core::mth;
use mc_render::transform::TransformStack;

/// 源 `Entity`/`Mob`/`Player` 中相机所需的字段。
#[derive(Debug, Clone, Copy)]
pub struct CameraEntity {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub xo: f32,
    pub yo: f32,
    pub zo: f32,
    pub height_offset: f32,
    pub y_rot: f32,
    pub y_rot_o: f32,
    pub x_rot: f32,
    pub x_rot_o: f32,
    pub health: i32,
    pub death_time: i32,
    pub hurt_time: i32,
    pub hurt_duration: i32,
    pub hurt_dir: f32,
    pub walk_dist: f32,
    pub walk_dist_o: f32,
    pub bob: f32,
    pub o_bob: f32,
    pub tilt: f32,
    pub o_tilt: f32,
}

/// 源 `GameRenderer::getFov`（`GameRenderer.cpp:398-412`）。
#[allow(clippy::too_many_arguments)]
pub fn get_fov(
    o_fov: f32,
    fov_state: f32,
    fov_offset: f32,
    fov_offset_o: f32,
    a: f32,
    apply_effects: bool,
    under_water: bool,
    health: i32,
    death_time: i32,
) -> f32 {
    let mut fov = 70.0f32;
    if apply_effects {
        fov *= o_fov + (fov_state - o_fov) * a;
    }
    if under_water {
        fov = 60.0;
    }
    if health <= 0 {
        let duration = death_time as f32 + a;
        fov /= (1.0 - 500.0 / (duration + 500.0)) * 2.0f32 + 1.0f32;
    }
    fov + fov_offset_o + (fov_offset - fov_offset_o) * a
}

/// 源 `GameRenderer::bobHurt`（`GameRenderer.cpp:498-518`）。
pub fn bob_hurt(player: &CameraEntity, a: f32, stack: &mut TransformStack) {
    let mut hurt = player.hurt_time as f32 - a;

    if player.health <= 0 {
        let duration = player.death_time as f32 + a;
        stack.rotate(40.0 - (40.0 * 200.0) / (duration + 200.0), 0.0, 0.0, 1.0);
    }

    if player.hurt_time <= 0 {
        return;
    }

    hurt /= player.hurt_duration as f32;
    hurt = mth::sin(hurt * hurt * hurt * hurt * mth::PI);

    let rr = player.hurt_dir;

    stack.rotate(-rr, 0.0, 1.0, 0.0);
    stack.rotate(-hurt * 14.0, 0.0, 0.0, 1.0);
    stack.rotate(rr, 0.0, 1.0, 0.0);
}

/// 源 `GameRenderer::bobView`（`GameRenderer.cpp:521-536`）。
pub fn bob_view(player: &CameraEntity, a: f32, stack: &mut TransformStack) {
    let wda = player.walk_dist - player.walk_dist_o;
    let b = -(player.walk_dist + wda * a);
    let bob = player.o_bob + (player.bob - player.o_bob) * a;
    let tilt = player.o_tilt + (player.tilt - player.o_tilt) * a;

    let s = mth::sin(b * mth::PI);
    let c = mth::cos(b * mth::PI);
    stack.translate(s * bob * 0.5f32, -(c * bob).abs(), 0.0);
    stack.rotate(s * bob * 3.0, 0.0, 0.0, 1.0);
    let c2 = mth::cos(b * mth::PI - 0.2f32);
    stack.rotate((c2 * bob).abs() * 5.0, 1.0, 0.0, 0.0);
    stack.rotate(tilt, 1.0, 0.0, 0.0);
}

/// 源 `GameRenderer::moveCameraToPlayer`（`GameRenderer.cpp:415-495`）的第一人称分支。
///
/// 睡眠与第三人称分支需要 `Level::clip`，留待后续卡。
#[allow(clippy::too_many_arguments)]
pub fn move_camera_first_person(
    player: &CameraEntity,
    a: f32,
    camera_roll: f32,
    camera_roll_o: f32,
    fixed_camera: bool,
    stack: &mut TransformStack,
) {
    let height_offset = player.height_offset - 1.62f32;

    stack.rotate(
        camera_roll_o + (camera_roll - camera_roll_o) * a,
        0.0,
        0.0,
        1.0,
    );

    stack.translate(0.0, 0.0, -0.1);

    if !fixed_camera {
        stack.rotate(
            player.x_rot_o + (player.x_rot - player.x_rot_o) * a,
            1.0,
            0.0,
            0.0,
        );
        stack.rotate(
            player.y_rot_o + (player.y_rot - player.y_rot_o) * a + 180.0,
            0.0,
            1.0,
            0.0,
        );
    }
    stack.translate(0.0, height_offset, 0.0);
}
