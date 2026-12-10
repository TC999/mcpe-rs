//! 物品堆叠判定（源 world/item/ItemInstance.cpp）。
//! 对应 PORT-CLIENT-045：isStackable（静态/实例）、isDamageableItem、isStackedByData。

pub struct ItemStackData {
    pub id: i32,
    pub count: i32,
    pub aux: i32,
    pub max_stack: i32,
    pub max_damage: i32,
    pub damage: i32,
    pub stacked_by_data: bool,
}

impl ItemStackData {
    pub fn is_damageable(&self) -> bool {
        self.max_damage > 0
    }
    pub fn is_damaged(&self) -> bool {
        self.damage > 0
    }
    pub fn instance_is_stackable(&self) -> bool {
        self.max_stack > 1 && (!self.is_damageable() || !self.is_damaged())
    }
}

/// 源 ItemInstance::isStackable(a, b)。
pub fn is_stackable(a: Option<&ItemStackData>, b: Option<&ItemStackData>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    a.id == b.id && b.instance_is_stackable() && (!b.stacked_by_data || a.aux == b.aux)
}
