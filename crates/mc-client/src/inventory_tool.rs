//! 背包层攻击/破坏汇总（源 world/entity/player/Inventory.cpp）。
//! 对应 PORT-CLIENT-116：选中物品的伤害/破坏权限/破坏速度，含 id>=256 门槛。

/// 选中物品的视图（None 表示无选中物品）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectedItem {
    pub id: i32,
    pub attack_damage: i32,
    pub can_destroy_special: bool,
    pub destroy_speed: f32,
}

/// 源 getAttackDamage：有物品用其伤害，否则 1。
pub fn inventory_attack_damage(item: Option<&SelectedItem>) -> i32 {
    match item {
        Some(it) => it.attack_damage,
        None => 1,
    }
}

/// 源 canDestroy：材质总可破坏 → true；否则看物品的 canDestroySpecial；无物品 → false。
pub fn inventory_can_destroy(
    item: Option<&SelectedItem>,
    material_always_destroyable: bool,
) -> bool {
    if material_always_destroyable {
        return true;
    }
    match item {
        Some(it) => it.can_destroy_special,
        None => false,
    }
}

/// 源 getDestroySpeed：仅当选中物品 id >= 256（非方块物品）时才用其速度，否则 1.0。
pub fn inventory_destroy_speed(item: Option<&SelectedItem>) -> f32 {
    if let Some(it) = item {
        if it.id >= 256 {
            return it.destroy_speed;
        }
    }
    1.0
}
