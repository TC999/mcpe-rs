//! 门板面亮度与纹理翻转（源 client/renderer/TileRenderer.cpp 的 tesselateDoorInWorld）。
//! 对应 PORT-CLIENT-085：三档亮度优先级、lightEmission 覆盖、负纹理翻转。

/// 面亮度输入。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceBrightness {
    /// 相邻方块亮度（源 getBrightness(neighbor)）。
    pub neighbor: f32,
    /// 本方块中心亮度。
    pub center: f32,
    /// 形状是否"不满"（yy0>0 / yy1<1 / zz0>0 / zz1<1），为真时取中心亮度。
    pub partial: bool,
    /// 方块发光等级（>0 时亮度强制 1.0）。
    pub light_emission: i32,
}

/// 源逻辑：邻居亮度 → 若 partial 取中心 → 若 lightEmission>0 取 1.0。
pub fn door_face_brightness(fb: &FaceBrightness) -> f32 {
    let mut br = fb.neighbor;
    if fb.partial {
        br = fb.center;
    }
    if fb.light_emission > 0 {
        br = 1.0;
    }
    br
}

/// 源纹理翻转：tex < 0 时翻转为 -tex 并置 xFlipTexture。
pub fn door_face_texture(tex: i32) -> (i32, bool) {
    if tex < 0 {
        (-tex, true)
    } else {
        (tex, false)
    }
}
