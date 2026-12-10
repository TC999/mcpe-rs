//! 物品面板文本颜色（源 components/ItemPane.cpp 的 renderBatch 纯逻辑）。
//! 对应 PORT-CLIENT-051：canCraft 时的 active 色 + 阴影，否则 inactive 双色。

pub const RGB_ACTIVE: u32 = 0xfff0_f0f0u32;
pub const RGB_INACTIVE: u32 = 0xc063_5558u32;
pub const RGB_INACTIVE_SHADOW: u32 = 0xc0aa_aaaau32;

/// 源 renderBatch 的文本颜色决策（canCraft 与否）。
pub fn item_text_color(can_craft: bool) -> (u32, u32) {
    if can_craft {
        (RGB_ACTIVE, RGB_ACTIVE)
    } else {
        (RGB_INACTIVE, RGB_INACTIVE_SHADOW)
    }
}
