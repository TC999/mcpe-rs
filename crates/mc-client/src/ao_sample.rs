//! AO 邻居亮度采样与四角组合（源 client/renderer/TileRenderer.cpp 的 blsmooth 分支）。
//! 对应 PORT-CLIENT-093：4 主邻居 + 4 对角条件采样 + 4 角平均。

/// 源 AO 采样的输入（已按坐标取好亮度值）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AoInputs {
    /// 中心 (x, y, z)。
    pub center: f32,
    /// (x-1, y, z)。
    pub x_minus: f32,
    /// (x, y, z-1)。
    pub z_minus: f32,
    /// (x, y, z+1)。
    pub z_plus: f32,
    /// (x+1, y, z)。
    pub x_plus: f32,
    /// 对角 (x-1, y, z-1)。
    pub diag_xm_zm: f32,
    /// 对角 (x-1, y, z+1)。
    pub diag_xm_zp: f32,
    /// 对角 (x+1, y, z-1)。
    pub diag_xp_zm: f32,
    /// 对角 (x+1, y, z+1)。
    pub diag_xp_zp: f32,
    /// 透明标志：z-1 邻居。
    pub trans_z_minus: bool,
    /// 透明标志：z+1 邻居。
    pub trans_z_plus: bool,
    /// 透明标志：x-1 邻居。
    pub trans_x_minus: bool,
    /// 透明标志：x+1 邻居。
    pub trans_x_plus: bool,
}

/// 源对角采样：若两侧任一透明则取对角实测值，否则退化为相邻主邻居。
fn corner_or(side_a: bool, side_b: bool, diag: f32, fallback: f32) -> f32 {
    if side_a || side_b {
        diag
    } else {
        fallback
    }
}

/// 返回 [ll1, ll2, ll3, ll4]（对应源 c1..c4 的亮度）。
pub fn ao_corner_lights(inp: &AoInputs) -> [f32; 4] {
    let llxyz = corner_or(
        inp.trans_z_minus,
        inp.trans_x_minus,
        inp.diag_xm_zm,
        inp.x_minus,
    );
    let llxy_z = corner_or(
        inp.trans_z_plus,
        inp.trans_x_minus,
        inp.diag_xm_zp,
        inp.x_minus,
    );
    let llx_yz = corner_or(
        inp.trans_z_minus,
        inp.trans_x_plus,
        inp.diag_xp_zm,
        inp.x_plus,
    );
    let llx_y_z = corner_or(
        inp.trans_z_plus,
        inp.trans_x_plus,
        inp.diag_xp_zp,
        inp.x_plus,
    );

    let ll1 = (llxy_z + inp.x_minus + inp.z_plus + inp.center) / 4.0;
    let ll4 = (inp.z_plus + inp.center + llx_y_z + inp.x_plus) / 4.0;
    let ll3 = (inp.center + inp.z_minus + inp.x_plus + llx_yz) / 4.0;
    let ll2 = (inp.x_minus + llxyz + inp.center + inp.z_minus) / 4.0;

    [ll1, ll2, ll3, ll4]
}
