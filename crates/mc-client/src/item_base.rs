//! 物品攻击/破坏基类（源 world/item/Item.h 的默认实现）。
//! 对应 PORT-CLIENT-063：getAttackDamage、canDestroySpecial。

pub struct ItemBase {
    pub attack_damage: i32,
    pub can_destroy_special: bool,
}

impl ItemBase {
    pub fn get_attack_damage(&self) -> i32 {
        self.attack_damage
    }
    pub fn can_destroy_special(&self) -> bool {
        self.can_destroy_special
    }
}
