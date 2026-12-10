//! 矿石掉落（源 world/level/tile/OreTile.h 的 getResource 等）。
//! 对应 PORT-CLIENT-060：掉落物品/数量/aux 判定。

pub const TILE_COAL_ORE: i32 = 16;
pub const TILE_EMERALD_ORE: i32 = 129;
pub const TILE_LAPIS_ORE: i32 = 21;
pub const ITEM_COAL: i32 = 263;
pub const ITEM_EMERALD: i32 = 388;
pub const DYE_BLUE: i32 = 4;

pub fn ore_resource(tile_id: i32) -> i32 {
    if tile_id == TILE_COAL_ORE {
        ITEM_COAL
    } else if tile_id == TILE_EMERALD_ORE {
        ITEM_EMERALD
    } else if tile_id == TILE_LAPIS_ORE {
        DYE_BLUE // 青金石掉落蓝染料（item id 351，aux 4）
    } else {
        tile_id
    }
}

pub fn ore_resource_count(tile_id: i32, random: i32) -> i32 {
    if tile_id == TILE_LAPIS_ORE {
        4 + random
    } else {
        1
    }
}

pub fn ore_aux(tile_id: i32) -> i32 {
    if tile_id == TILE_LAPIS_ORE {
        DYE_BLUE
    } else {
        0
    }
}
