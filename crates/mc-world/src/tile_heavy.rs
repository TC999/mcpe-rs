//! 源 `world/level/tile/HeavyTile.{h,cpp}` 与 `GravelTile.h`（PORT-NET-093）。
//!
//! 重力方块（沙 12 / 砾石 13 均用 HeavyTile 基类）：`onPlace`/`neighborChanged` 调度 `addToTickNextTick`（delay=2）；
//! `tick`（非客户端）→ `checkSlide`：下方可穿过时——若 `instaFall` 或周围 32 格区块未全部加载，直接瞬移下落到最近支撑面；
//! 否则生成 `FallingTile` 实体加入 Level。
//!
//! 差异登记：
//! - `instaFall` 为源 `static bool HeavyTile::instaFall`（默认 false）；Rust 以 `AtomicBool` 表达（测试/特性可设）；
//! - 源 `Level::hasChunksAt(x-r,...)` → Rust `has_chunks_at` / `has_chunks_at_box`（既有实现）；
//! - `Tile::neighborChanged` 仅 HeavyTile/GravelTile 已接线（`Level::update_neighbors_at` 对 12/13 调本模块）；
//! - `GravelTile::getResource`（10% flint）属掉落表，既有 `tile_drop` 差异不在本卡；
//! - `HeavyTile::falling` / `onLand` 虚钩子为基类空实现 → 不建模。

use crate::level::Level;
use mc_core::random::Random;
use std::sync::atomic::{AtomicBool, Ordering};

/// 源 `Tile::sand`（Tile.cpp:172）。
pub const SAND_ID: i32 = 12;
/// 源 `Tile::gravel`（Tile.cpp:173）。
pub const GRAVEL_ID: i32 = 13;
/// 源 `HeavyTile::getTickDelay(Level*)`（HeavyTile.cpp:35-37）= 2。
pub const HEAVY_TICK_DELAY: i32 = 2;
/// 源 `Tile::fire->id`（Tile.cpp:273）。
const FIRE_TILE_ID: i32 = 51;

/// 源 `HeavyTile::instaFall`（HeavyTile.cpp:8，默认 false）。
pub static INSTA_FALL: AtomicBool = AtomicBool::new(false);

/// 是否 HeavyTile 子类（沙 / 砾石）。
pub fn is_heavy(tile_id: i32) -> bool {
    tile_id == SAND_ID || tile_id == GRAVEL_ID
}

/// 源 `HeavyTile::onPlace`（HeavyTile.cpp:18-20）：`addToTickNextTick(x, y, z, id, getTickDelay(level))`。
pub fn on_place(level: &mut Level, x: i32, y: i32, z: i32, tile_id: i32) {
    level.add_to_tick_next_tick(x, y, z, tile_id, HEAVY_TICK_DELAY);
}

/// 源 `HeavyTile::neighborChanged`（HeavyTile.cpp:22-24）：同 `onPlace` 调度。
pub fn neighbor_changed(level: &mut Level, x: i32, y: i32, z: i32, tile_id: i32, _changed: i32) {
    level.add_to_tick_next_tick(x, y, z, tile_id, HEAVY_TICK_DELAY);
}

/// 源 `Tile::tick` 分派（`Level::tickPendingTicks` 的 `Tile::tiles[id]->tick(level, x, y, z, &random)`）。
/// 仅 HeavyTile/Gravel 已移植；其余方块 tick（Bush/Cactus/CropTile/Fire/Grass/Ice/Leaf/Liquid/Mushroom/
/// RedStoneOre/Reed/Sapling/Snow/Stair/Stem/TopSnow/Torch 等）未移植 → no-op（差异登记）。
pub fn tile_tick(level: &mut Level, tile_id: i32, x: i32, y: i32, z: i32, _random: &mut Random) {
    if !is_heavy(tile_id) {
        return;
    }
    // 源 `HeavyTile::tick`（HeavyTile.cpp:26-32）：`if (!level->isClientSide) checkSlide(level, x, y, z);`
    if !level.is_client_side {
        check_slide(level, x, y, z, tile_id);
    }
}

/// 源 `HeavyTile::isFree(Level*, x, y, z)`（HeavyTile.cpp:43-53）：
/// `t == 0` / `t == Tile::fire` / 材质为 water/lava → true，否则 false。
pub fn is_free(level: &Level, x: i32, y: i32, z: i32) -> bool {
    let t = level.get_tile(x, y, z);
    if t == 0 {
        return true;
    }
    if t == FIRE_TILE_ID {
        return true;
    }
    match crate::tile_table::tile(t as u8) {
        Some(def) => {
            def.material == crate::material::materials::WATER
                || def.material == crate::material::materials::LAVA
        }
        None => false,
    }
}

/// 源 `HeavyTile::checkSlide`（HeavyTile.cpp:55-75，private）。
/// 注意：条件求值顺序保持源 `isFree(x, y-1, z) && y >= 0`（先查 `y-1` 再判 `y`）。
pub fn check_slide(level: &mut Level, x: i32, y: i32, z: i32, tile_id: i32) {
    if is_free(level, x, y - 1, z) && y >= 0 {
        let r = 32;
        if INSTA_FALL.load(Ordering::Relaxed) || !level.has_chunks_at(x, y, z, r) {
            level.set_tile(x, y, z, 0);
            let mut y2 = y;
            while is_free(level, x, y2 - 1, z) && y2 > 0 {
                y2 -= 1;
            }
            if y2 > 0 {
                level.set_tile(x, y2, z, tile_id);
            }
        } else if !level.is_client_side {
            let data = level.get_data(x, y, z);
            let ft = crate::entity::falling_tile::FallingTile::new_at(
                &level.counter,
                x as f32 + 0.5,
                y as f32 + 0.5,
                z as f32 + 0.5,
                tile_id,
                data,
            );
            level.add_falling_tile(ft);
        }
    }
}
