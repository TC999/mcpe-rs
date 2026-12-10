//! 游戏模式方块交互（源 `client/gamemode/GameMode.cpp`）。
//!
//! 对应 PORT-CLIENT-041：`startDestroyBlock` 的弓跳过、`destroyBlock` 的不可破坏世界判定、
//! `useItemOn` 的基岩/方块使用/手持物品/创意模式分支。

/// 源 `Item::bow->id`（弓 261+256=517）。
pub const ITEM_BOW: i32 = 517;
/// 源 `Tile::invisible_bedrock->id`（8）。
pub const TILE_INVISIBLE_BEDROCK: i32 = 8;
/// 源 `Tile::leaves->id`（18）。
pub const TILE_LEAVES: i32 = 18;
/// 源 `Material::plant`（植物材质 id 3）。
pub const MATERIAL_PLANT: i32 = 3;

/// 一个方块的视图（源 `Tile` 子集）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileView {
    pub id: i32,
    /// 源 `material`：`plant` 用 3，其余用 0（stone）。
    pub material: i32,
    /// 源 `Tile::use`：被点击时返回是否消耗/处理。
    pub on_use: bool,
}

/// 源 `GameMode::destroyBlock`（`:55-85`）的纯逻辑。
/// 返回 `setTile` 是否发生变更。
pub fn destroy_block(tile: Option<TileView>, immutable_world: bool, tile_set_ok: bool) -> bool {
    let Some(old) = tile else {
        return false;
    };
    if immutable_world && old.id != TILE_LEAVES && old.material != MATERIAL_PLANT {
        return false;
    }
    tile_set_ok
}

/// 源 `GameMode::startDestroyBlock`（`:48-53`）：手持弓 → 跳过。
pub fn start_destroy_block(carried_item_id: i32) -> bool {
    if carried_item_id == ITEM_BOW {
        return false;
    }
    true
}

/// 源 `GameMode::useItemOn`（`:87-112`）的纯逻辑。
pub fn use_item_on(
    level_tile: i32,
    tile_use: Option<bool>,
    item_null: bool,
    #[allow(unused_variables)] creative: bool,
    item_use_on: bool,
) -> bool {
    if level_tile == TILE_INVISIBLE_BEDROCK {
        return false;
    }
    if level_tile > 0 {
        if let Some(used) = tile_use {
            if used {
                return true;
            }
        }
    }
    if item_null {
        return false;
    }
    item_use_on
}
