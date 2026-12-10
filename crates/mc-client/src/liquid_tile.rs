//! 液体方块属性（源 world/level/tile/LiquidTile.h）。
//! 对应 PORT-CLIENT-062：拾取判定、tick 间隔、资源。

pub const MATERIAL_WATER: i32 = 0;
pub const MATERIAL_LAVA: i32 = 1;

pub fn liquid_may_pick(liquid: bool, data: i32) -> bool {
    liquid && data == 0
}

pub fn liquid_tick_delay(material: i32) -> i32 {
    if material == 0 {
        5
    } else if material == 1 {
        30
    } else {
        0
    }
}

pub fn liquid_resource(data: i32, random: i32) -> i32 {
    let _ = (data, random);
    0
}

pub fn liquid_render_shape() -> i32 {
    1
}
