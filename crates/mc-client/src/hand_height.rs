//! 手持物品高度插值（源 client/renderer/ItemInHandRenderer.cpp 的 tick/itemPlaced/itemUsed）。
//! 对应 PORT-CLIENT-073：选中物品高度向 1 插值，单帧最大 0.4。

pub const MAX_HEIGHT_STEP: f32 = 0.4;
pub const TARGET_HEIGHT: f32 = 1.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct HandHeight {
    pub height: f32,
    pub o_height: f32,
}

impl HandHeight {
    /// 源 tick：oHeight 保存旧值，height 向目标插值（步长限制 ±0.4）。
    /// 源用两条独立 if 而非 clamp（NaN 时 clamp 返回 NaN，if 保持 NaN，行为一致但保留原结构）。
    #[allow(clippy::manual_clamp)]
    pub fn tick(&mut self) {
        self.o_height = self.height;
        let mut dd = TARGET_HEIGHT - self.height;
        if dd < -MAX_HEIGHT_STEP {
            dd = -MAX_HEIGHT_STEP;
        }
        if dd > MAX_HEIGHT_STEP {
            dd = MAX_HEIGHT_STEP;
        }
        self.height += dd;
    }

    /// 源 itemPlaced/itemUsed：高度归零。
    pub fn reset(&mut self) {
        self.height = 0.0;
    }
}
