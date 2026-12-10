//! 锄头耕地转换（源 world/item/HoeItem.cpp）。
//! 对应 PORT-CLIENT-043：耕地条件、耕地设置、种子掉落分支。

pub const TILE_GRASS: i32 = 2;
pub const TILE_DIRT: i32 = 3;
pub const TILE_FARMLAND: i32 = 60;
pub const ITEM_SEEDS_WHEAT: i32 = 315;

pub fn hoe_use_on(
    face: i32,
    above: i32,
    target_type: i32,
    client_side: bool,
    random_hit: bool,
) -> (bool, bool) {
    if face != 0 || above != 0 {
        return (false, false);
    }
    if target_type != TILE_GRASS && target_type != TILE_DIRT {
        return (false, false);
    }
    if client_side {
        return (true, false);
    }
    let seed = target_type == TILE_GRASS && random_hit;
    (true, seed)
}
