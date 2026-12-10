//! 物品基础属性（源 world/item/Item.h 的 canBeDepleted 等）。
//! 对应 PORT-CLIENT-048：可消耗判定、基础方法。

pub struct ItemAttrs {
    pub max_damage: i32,
    pub stacked_by_data: bool,
}

impl ItemAttrs {
    /// 源 Item::canBeDepleted（Item.h:240-242）：maxDamage>0 且非按 aux 堆叠。
    pub fn can_be_depleted(&self) -> bool {
        self.max_damage > 0 && !self.stacked_by_data
    }
    /// 源 Item::isDamageableItem。
    pub fn is_damageable(&self) -> bool {
        self.max_damage > 0
    }
}
