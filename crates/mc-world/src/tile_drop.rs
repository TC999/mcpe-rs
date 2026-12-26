//! 方块破坏掉落（PORT-NET-072）。
//!
//! 移植源 `world/level/tile/Tile.cpp` 的 `spawnResources` / `popResource` / `playerDestroy` /
//! `getResource` / `getResourceCount` / `getSpawnResourcesAuxValue` 及其子类覆写：
//! GrassTile / TallGrass / CropTile / StemTile / BedTile / DoorTile / FurnaceTile / LightGemTile /
//! MelonTile / StoneSlabTile / OreTile / LeafTile / ClothTile / MultiTextureTile / QuartzBlockTile /
//! Sapling / TreeTile。
//!
//! 差异登记：`Tile::destroy` 基类空；TntTile::destroy 的 `data & EXPLODE_BIT` 引燃分支
//! （PrimedTnt 未移植）与 SoundType/音频（服务端无监听者）不在本模块。

use crate::level::Level;
use mc_core::random::Random;

// ---- 物品 id（源 Item.cpp 初始化） ----
// 物品 id = 源 `Item::items` 数组下标（源 Item 构造 `id = 参数 + 256`；与 `item_table::item` 一致）。
// PORT-NET-097：原常量漏 +256（误用 Item.cpp 构造参数），会导致掉落物 id 与物品表/背包不一致。
/// 源 `Item::apple`（Item.cpp:172；id 260）。
pub const ITEM_APPLE: i32 = 260;
/// 源 `Item::coal`（Item.cpp:175；id 263）。
pub const ITEM_COAL: i32 = 263;
/// 源 `Item::emerald`（Item.cpp:176；id 264）。
pub const ITEM_EMERALD: i32 = 264;
/// 源 `Item::seeds_wheat`（Item.cpp:207；id 295）。
pub const ITEM_SEEDS_WHEAT: i32 = 295;
/// 源 `Item::wheat`（Item.cpp:208；id 296）。
pub const ITEM_WHEAT: i32 = 296;
/// 源 `Item::door_wood`（Item.cpp:242；id 324）。
pub const ITEM_DOOR_WOOD: i32 = 324;
/// 源 `Item::door_iron`（Item.cpp:248；id 330）。
pub const ITEM_DOOR_IRON: i32 = 330;
/// 源 `Item::yellowDust`（Item.cpp:266；id 348）。
pub const ITEM_YELLOW_DUST: i32 = 348;
/// 源 `Item::dye_powder`（Item.cpp:269；id 351）。
pub const ITEM_DYE_POWDER: i32 = 351;
/// 源 `Item::bed`（Item.cpp:273；id 355）。
pub const ITEM_BED: i32 = 355;
/// 源 `Item::shears`（Item.cpp:275；id 359）。
pub const ITEM_SHEARS: i32 = 359;
/// 源 `Item::melon`（Item.cpp:276；id 360）。
pub const ITEM_MELON: i32 = 360;
/// 源 `Item::seeds_melon`（Item.cpp:277；id 362）。
pub const ITEM_SEEDS_MELON: i32 = 362;
/// 源 `Item::flint`（Item.cpp:243）。
pub const ITEM_FLINT: i32 = 318;
/// 源 `Item::snowBall`（Item.cpp:250；构造参数 76 → Rust 物品 id = 256 + 76 = 332）。
pub const ITEM_SNOWBALL: i32 = 332;

// ---- 方块 id（源 Tile::initTiles） ----
pub const TILE_GRASS: u8 = 2;
pub const TILE_DIRT: u8 = 3;
/// 源 `Tile::gravel`（Tile.cpp:173）。
pub const TILE_GRAVEL: u8 = 13;
pub const TILE_SAPLING: u8 = 6;
pub const TILE_COAL_ORE: u8 = 16;
pub const TILE_TREE_TRUNK: u8 = 17;
pub const TILE_LEAVES: u8 = 18;
pub const TILE_LAPIS_ORE: u8 = 21;
pub const TILE_BED: u8 = 26;
pub const TILE_TALLGRASS: u8 = 31;
pub const TILE_CLOTH: u8 = 35;
pub const TILE_STONE_SLAB: u8 = 43;
pub const TILE_STONE_SLAB_HALF: u8 = 44;
pub const TILE_EMERALD_ORE: u8 = 56;
pub const TILE_CROPS: u8 = 59;
pub const TILE_FURNACE: u8 = 61;
pub const TILE_FURNACE_LIT: u8 = 62;
pub const TILE_DOOR_WOOD: u8 = 64;
pub const TILE_DOOR_IRON: u8 = 71;
pub const TILE_LIGHT_GEM: u8 = 89;
pub const TILE_STONE_BRICK_SMOOTH: u8 = 98;
pub const TILE_MELON: u8 = 103;
pub const TILE_MELON_STEM: u8 = 105;
/// 源 `Tile::topSnow`（Tile.cpp:226）。
pub const TILE_TOP_SNOW: u8 = 78;
/// 源 `Tile::ice`（Tile.cpp:227）。
pub const TILE_ICE: u8 = 79;
/// 源 `Tile::snow`（Tile.cpp:228）。
pub const TILE_SNOW: u8 = 80;
pub const TILE_QUARTZ_BLOCK: u8 = 155;
pub const TILE_LEAVES_CARRIED: u8 = 254;

/// 源 `LeafTile::LEAF_TYPE_MASK`（LeafTile.h:20）。
pub const LEAF_TYPE_MASK: i32 = 3;
/// 源 `LeafTile::NORMAL_LEAF`（LeafTile.h:27）。
pub const LEAF_NORMAL: i32 = 0;
/// 源 `BedTile::HEAD_PIECE_DATA`（BedTile.h:12）。
pub const BED_HEAD_PIECE_DATA: i32 = 8;
/// 源 `DyePowderItem::BLUE`（DyePowderItem.h:25）。
pub const DYE_BLUE: i32 = 4;
/// 源 `DoorTile` 上半门数据位：`(data & 8) != 0`（DoorTile.cpp:192）。
pub const DOOR_TOP_BIT: i32 = 8;

fn is_bed_head_piece(data: i32) -> bool {
    (data & BED_HEAD_PIECE_DATA) != 0
}

/// 源 `Tile::getResourceCount(Random*)`（Tile.cpp:587-590）与子类覆写。
pub fn resource_count(tile_id: u8, random: &mut Random) -> i32 {
    match tile_id {
        // LeafTile::getResourceCount（LeafTile.h:157-159）。
        TILE_LEAVES | TILE_LEAVES_CARRIED => {
            if random.next_int_bounded(20) == 0 {
                1
            } else {
                0
            }
        }
        // OreTile::getResourceCount（OreTile.h:27-30）：lapisOre → 4 + nextInt(5)。
        TILE_LAPIS_ORE => 4 + random.next_int_bounded(5),
        // StoneSlabTile::getResourceCount（StoneSlabTile.cpp:108-112）。
        TILE_STONE_SLAB => 2,
        TILE_STONE_SLAB_HALF => 1,
        // CropTile/StemTile 显式 1（CropTile.cpp:107-109 / StemTile.cpp:150-152）。
        TILE_CROPS | TILE_MELON_STEM => 1,
        // LightGemTile::getResourceCount（LightGemTile.cpp:8-10）。
        TILE_LIGHT_GEM => 2 + random.next_int_bounded(3),
        // MelonTile::getResourceCount（MelonTile.cpp:24-26）。
        TILE_MELON => 3 + random.next_int_bounded(5),
        // SnowTile::getResourceCount（SnowTile.h:26-28）：4。
        TILE_SNOW => 4,
        // IceTile/TopSnowTile::getResourceCount（IceTile.h:29-31 / TopSnowTile.h:68-70）：0。
        TILE_ICE | TILE_TOP_SNOW => 0,
        _ => 1,
    }
}

/// 源 `Tile::getResource(int, Random*)`（Tile.cpp:592-595）与子类覆写。
pub fn resource(tile_id: u8, data: i32, random: &mut Random) -> i32 {
    match tile_id {
        // GrassTile::getResource（GrassTile.cpp:52-54）→ Tile::dirt->getResource(0) = 3。
        TILE_GRASS => TILE_DIRT as i32,
        // TallGrass::getResource（TallGrass.cpp:38-43）。
        TILE_TALLGRASS => {
            if random.next_int_bounded(8) == 0 {
                ITEM_SEEDS_WHEAT
            } else {
                -1
            }
        }
        // CropTile::getResource（CropTile.cpp:100-105）。
        TILE_CROPS => {
            if data == 7 {
                ITEM_WHEAT
            } else {
                -1
            }
        }
        // StemTile::getResource（StemTile.cpp:146-148）。
        TILE_MELON_STEM => -1,
        // DoorTile::getResource（DoorTile.cpp:191-195）。
        TILE_DOOR_WOOD => {
            if (data & DOOR_TOP_BIT) != 0 {
                0
            } else {
                ITEM_DOOR_WOOD
            }
        }
        TILE_DOOR_IRON => {
            if (data & DOOR_TOP_BIT) != 0 {
                0
            } else {
                ITEM_DOOR_IRON
            }
        }
        // BedTile::getResource（BedTile.cpp:158-163）。
        TILE_BED => {
            if is_bed_head_piece(data) {
                0
            } else {
                ITEM_BED
            }
        }
        // FurnaceTile::getResource（FurnaceTile.cpp:22-25）。
        TILE_FURNACE | TILE_FURNACE_LIT => TILE_FURNACE as i32,
        // LightGemTile::getResource（LightGemTile.cpp:12-14）。
        TILE_LIGHT_GEM => ITEM_YELLOW_DUST,
        // MelonTile::getResource（MelonTile.cpp:20-22）。
        TILE_MELON => ITEM_MELON,
        // GravelTile::getResource（GravelTile.h:24-27）：10% flint，否则自身 id。
        TILE_GRAVEL => {
            if random.next_int_bounded(10) == 0 {
                ITEM_FLINT
            } else {
                TILE_GRAVEL as i32
            }
        }
        // StoneSlabTile::getResource（StoneSlabTile.cpp:104-106）。
        TILE_STONE_SLAB | TILE_STONE_SLAB_HALF => TILE_STONE_SLAB_HALF as i32,
        // OreTile::getResource（OreTile.h:20-25）。
        TILE_COAL_ORE => ITEM_COAL,
        TILE_EMERALD_ORE => ITEM_EMERALD,
        TILE_LAPIS_ORE => ITEM_DYE_POWDER,
        // LeafTile::getResource（LeafTile.h:161-163）。
        TILE_LEAVES | TILE_LEAVES_CARRIED => TILE_SAPLING as i32,
        // SnowTile/TopSnowTile::getResource（SnowTile.h:22-24 / TopSnowTile.h:64-66）：snowBall。
        TILE_SNOW | TILE_TOP_SNOW => ITEM_SNOWBALL,
        _ => tile_id as i32,
    }
}

/// 源 `Tile::getSpawnResourcesAuxValue(int)`（Tile.cpp:699-702）与子类覆写。
pub fn spawn_resources_aux_value(tile_id: u8, data: i32) -> i32 {
    match tile_id {
        // ClothTile.h:37-39 / MultiTextureTile.h:31-33 / QuartzBlockTile.h:58-60 / TreeTile.h:62-64。
        TILE_CLOTH | TILE_STONE_BRICK_SMOOTH | TILE_QUARTZ_BLOCK | TILE_TREE_TRUNK => data,
        // LeafTile.h:196-198 / Sapling.h:127-129（TYPE_MASK = 3）。
        TILE_LEAVES | TILE_LEAVES_CARRIED | TILE_SAPLING => data & LEAF_TYPE_MASK,
        // OreTile.h:34-38：lapisOre spawns blue dye。
        TILE_LAPIS_ORE => DYE_BLUE,
        // StoneSlabTile.cpp:153-155（TYPE_MASK = 7）。
        TILE_STONE_SLAB | TILE_STONE_SLAB_HALF => data & 7,
        _ => 0,
    }
}

/// 源 `Tile::popResource(Level*, int, int, int, ItemInstance)`（Tile.cpp:478-489）。
///
/// 源守卫 `level->isClientSide || levelData.getGameType() == Creative`：本模块调用点仅在
/// 服务端生存分支（RemoveBlock：`isSurvivalType() && canDestroy`），等价于 false。
#[allow(clippy::too_many_arguments)]
fn pop_resource(
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    item_id: i32,
    count: i32,
    aux: i32,
    random: &mut Random,
) {
    let s = 0.7f32;
    let xo = random.next_float() * s + (1.0 - s) * 0.5;
    let yo = random.next_float() * s + (1.0 - s) * 0.5;
    let zo = random.next_float() * s + (1.0 - s) * 0.5;
    let idx = level.spawn_item(
        x as f32 + xo,
        y as f32 + yo,
        z as f32 + zo,
        item_id,
        count,
        aux,
        random,
    );
    level.item_entities[idx].throw_time = 10;
}

/// 源 `Tile::spawnResources(Level*, int, int, int, int, float)`（Tile.cpp:455-471）。
#[allow(clippy::too_many_arguments)]
fn spawn_resources_base(
    level: &mut Level,
    tile_id: u8,
    x: i32,
    y: i32,
    z: i32,
    data: i32,
    odds: f32,
    random: &mut Random,
) {
    let count = resource_count(tile_id, random);
    for _ in 0..count {
        if random.next_float() > odds {
            continue;
        }
        let type_ = resource(tile_id, data, random);
        if type_ <= 0 {
            continue;
        }
        let s = 0.7f32;
        let xo = random.next_float() * s + (1.0 - s) * 0.5;
        let yo = random.next_float() * s + (1.0 - s) * 0.5;
        let zo = random.next_float() * s + (1.0 - s) * 0.5;
        let aux = spawn_resources_aux_value(tile_id, data);
        let idx = level.spawn_item(
            x as f32 + xo,
            y as f32 + yo,
            z as f32 + zo,
            type_,
            1,
            aux,
            random,
        );
        level.item_entities[idx].throw_time = 10;
    }
}

/// 源 `Tile::spawnResources` 虚分派（含 LeafTile/CropTile/StemTile/BedTile 覆写）。
#[allow(clippy::too_many_arguments)]
pub fn spawn_resources(
    level: &mut Level,
    tile_id: u8,
    x: i32,
    y: i32,
    z: i32,
    data: i32,
    odds: f32,
    random: &mut Random,
) {
    if level.is_client_side {
        return;
    }
    match tile_id {
        // LeafTile::spawnResources（LeafTile.h:165-177）：不调用基类。
        TILE_LEAVES | TILE_LEAVES_CARRIED => {
            if random.next_int_bounded(20) == 0 {
                let type_ = resource(tile_id, data, random);
                let aux = spawn_resources_aux_value(tile_id, data);
                pop_resource(level, x, y, z, type_, 1, aux, random);
            }
            if (data & LEAF_TYPE_MASK) == LEAF_NORMAL && random.next_int_bounded(200) == 0 {
                pop_resource(level, x, y, z, ITEM_APPLE, 1, 0, random);
            }
            return;
        }
        // BedTile::spawnResources（BedTile.cpp:189-194）。
        TILE_BED => {
            if !is_bed_head_piece(data) {
                pop_resource(level, x, y, z, ITEM_BED, 1, 0, random);
            }
            return;
        }
        // CropTile::spawnResources（CropTile.cpp:81-98）：基类 + 额外种子。
        TILE_CROPS => {
            spawn_resources_base(level, tile_id, x, y, z, data, odds, random);
            for _ in 0..3 {
                if random.next_int_bounded(5 * 3) > data {
                    continue;
                }
                pop_resource(level, x, y, z, ITEM_SEEDS_WHEAT, 1, 0, random);
            }
            return;
        }
        // StemTile::spawnResources（StemTile.cpp:130-144）：基类 + 种子（0.6.1 仅 melonStem）。
        TILE_MELON_STEM => {
            spawn_resources_base(level, tile_id, x, y, z, data, odds, random);
            for _ in 0..3 {
                if random.next_int_bounded(5 * 3) > data {
                    continue;
                }
                pop_resource(level, x, y, z, ITEM_SEEDS_MELON, 1, 0, random);
            }
            return;
        }
        _ => {}
    }
    spawn_resources_base(level, tile_id, x, y, z, data, odds, random);
}

/// 源 `Tile::playerDestroy(Level*, Player*, int, int, int, int)`（Tile.cpp:642-646）
/// 与 TallGrass.cpp:45-55 / LeafTile.h:145-155 覆写。
///
/// `selected_item_id` 对应源 `player->getSelectedItem()->id`（玩家选中槽位物品，None = 空手）。
#[allow(clippy::too_many_arguments)]
pub fn player_destroy(
    level: &mut Level,
    tile_id: u8,
    x: i32,
    y: i32,
    z: i32,
    data: i32,
    selected_item_id: Option<i32>,
    random: &mut Random,
) {
    let holding_shears = selected_item_id == Some(ITEM_SHEARS);
    if !level.is_client_side && holding_shears {
        match tile_id {
            // TallGrass::playerDestroy（TallGrass.cpp:45-55）。
            TILE_TALLGRASS => {
                pop_resource(level, x, y, z, TILE_TALLGRASS as i32, 1, data, random);
                return;
            }
            // LeafTile::playerDestroy（LeafTile.h:145-155）。
            TILE_LEAVES | TILE_LEAVES_CARRIED => {
                pop_resource(
                    level,
                    x,
                    y,
                    z,
                    TILE_LEAVES as i32,
                    1,
                    data & LEAF_TYPE_MASK,
                    random,
                );
                return;
            }
            _ => {}
        }
    }
    spawn_resources(level, tile_id, x, y, z, data, 1.0, random);
}
