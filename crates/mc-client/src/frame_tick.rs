//! 帧末速度与雾距插值（源 `client/renderer/GameRenderer.cpp`）。
//!
//! 对应 PORT-CLIENT-040：`tick` 的 `_rotXlast/_rotYlast`（`0.4*pow(|rot|,1.2)*tickMult` 保留符号）、
//! `fogBr`/`thirdDistance`/`thirdRotation`/`thirdTilt` 的旧值保存与新值插值。

/// 源 `GameRenderer::tick`（`GameRenderer.cpp:738-793`）的旋转末速度。
pub fn rotation_last(rot: f32, max_tick: i32) -> f32 {
    let tick_mult = 1.0 / (1.0 + max_tick as f32);
    let mut v = 0.4 * rot.abs().powf(1.2) * tick_mult;
    if rot < 0.0 {
        v = -v;
    }
    v
}

/// 源 `tick` 的雾亮插值：`fogBr += (fogBrT - fogBr) * 0.1`。
pub fn lerp_fog(current: f32, target: f32) -> f32 {
    current + (target - current) * 0.1
}

/// 源 `tick` 的雾目标：`brr * (1-whiteness) + whiteness`，`whiteness=(3-viewDistance)/3`。
pub fn fog_target(brightness: f32, view_distance: i32) -> f32 {
    let whiteness = (3 - view_distance) as f32 / 3.0;
    brightness * (1.0 - whiteness) + whiteness
}

/// 源 `tick` 的状态（旧值保存 + 新值插值）。
#[derive(Debug, Clone, Default)]
pub struct TickFogState {
    pub fog_br: f32,
    pub fog_br_o: f32,
    pub third_distance: f32,
    pub third_distance_o: f32,
    pub third_rotation: f32,
    pub third_rotation_o: f32,
    pub third_tilt: f32,
    pub third_tilt_o: f32,
    pub fov_offset: f32,
    pub fov_offset_o: f32,
    pub camera_roll: f32,
    pub camera_roll_o: f32,
}

impl TickFogState {
    /// 源 `tick` 的旧值保存（`fogBrO = fogBr` 等，在插值前调用）。
    pub fn save_prev(&mut self) {
        self.fog_br_o = self.fog_br;
        self.third_distance_o = self.third_distance;
        self.third_rotation_o = self.third_rotation;
        self.third_tilt_o = self.third_tilt;
        self.fov_offset_o = self.fov_offset;
        self.camera_roll_o = self.camera_roll;
    }

    /// 源 `tick` 的雾更新：保存旧值 → 计算目标 → 插值。
    pub fn tick_fog(&mut self, brightness: f32, view_distance: i32) {
        self.save_prev();
        let target = fog_target(brightness, view_distance);
        self.fog_br = lerp_fog(self.fog_br, target);
    }
}
