//! 工具破坏速度（源 world/item/PickaxeItem.cpp / WeaponItem.h / Item.h）。
//! 对应 PORT-CLIENT-046：镐对金属/石头返回工具速度，武器对草返回特殊速度，基类返回 1。

pub fn pickaxe_destroy_speed(material: &str, speed: f32) -> f32 {
    if material == "metal" || material == "stone" {
        speed
    } else {
        1.0
    }
}

pub fn weapon_destroy_speed(material: &str, speed: f32) -> f32 {
    if material == "plant" {
        speed
    } else {
        1.0
    }
}

pub fn item_destroy_speed() -> f32 {
    1.0
}
