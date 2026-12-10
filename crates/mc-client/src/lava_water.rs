//! 岩浆遇水凝固（源 world/level/tile/LiquidTile.h 的 updateLiquid）。
//! 对应 PORT-CLIENT-070：岩浆邻水时按 data 转为黑曜石/石砖。

pub const TILE_OBSIDIAN: i32 = 49;
pub const TILE_STONE_BRICK: i32 = 108;

/// 返回 None 表示无变化；Some(tile_id) 表示替换。
pub fn lava_meets_water(is_lava: bool, has_water: bool, data: i32) -> Option<i32> {
    if !is_lava {
        return None;
    }
    if !has_water {
        return None;
    }
    if data == 0 {
        Some(TILE_OBSIDIAN)
    } else if data <= 4 {
        Some(TILE_STONE_BRICK)
    } else {
        None
    }
}
