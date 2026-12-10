//! 云层移动与 UV（源 client/renderer/LevelRenderer.cpp 的 renderClouds）。
//! 对应 PORT-CLIENT-107：三轴插值、x 轴时间漂移、floor 环绕、云平面高度。

use mc_core::mth;

/// 云层网格常量。
pub const CLOUD_S: i32 = 32;
pub const CLOUD_D: i32 = 256 / CLOUD_S;
pub const CLOUD_SCALE: f32 = 1.0 / 2048.0;
/// 源云层高度基准。
pub const CLOUD_BASE_Y: f32 = 128.0;
/// 源高度微调。
pub const CLOUD_Y_EPS: f32 = 0.33;
/// 源 x 轴时间漂移系数。
pub const CLOUD_DRIFT: f32 = 0.03;

/// 云层平面状态。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CloudPlane {
    /// 云平面 y。
    pub y: f32,
    /// 纹理 U 偏移。
    pub uo: f32,
    /// 纹理 V 偏移。
    pub vo: f32,
    /// 平移后的 x（已环绕）。
    pub xo: f32,
    /// 平移后的 z（已环绕）。
    pub zo: f32,
}

/// 源 renderClouds 的平面计算。
pub fn cloud_plane(
    player: (f32, f32, f32),
    player_old: (f32, f32, f32),
    alpha: f32,
    ticks: i32,
) -> CloudPlane {
    let y_offs = player_old.1 + (player.1 - player_old.1) * alpha;

    let time = ticks as f32 + alpha;
    // 注意：x 带时间漂移，z 不带。
    let mut xo = player_old.0 + (player.0 - player_old.0) * alpha + time * CLOUD_DRIFT;
    let mut zo = player_old.2 + (player.2 - player_old.2) * alpha;

    let x_offs = mth::floor(xo / 2048.0);
    let z_offs = mth::floor(zo / 2048.0);
    xo -= x_offs as f32 * 2048.0;
    zo -= z_offs as f32 * 2048.0;

    let y = CLOUD_BASE_Y - y_offs + CLOUD_Y_EPS;
    let uo = xo * CLOUD_SCALE;
    let vo = zo * CLOUD_SCALE;

    CloudPlane { y, uo, vo, xo, zo }
}

/// 源顶点循环的格点范围（从 -s*d 到 +s*d，步长 s）。
pub fn cloud_grid_points() -> Vec<(i32, i32)> {
    let s = CLOUD_S;
    let d = CLOUD_D;
    let mut out = Vec::new();
    let mut xx = -s * d;
    while xx < s * d {
        let mut zz = -s * d;
        while zz < s * d {
            out.push((xx, zz));
            zz += s;
        }
        xx += s;
    }
    out
}
