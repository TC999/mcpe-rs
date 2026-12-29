//! 源 `world/level/tile/TntTile.h`（PORT-NET-091）。
//!
//! TNT 方块（id 46）行为子集（全部在源头文件中内联）：
//! - `use`：手持 `Item::flintAndSteel` → `carried->hurt(1)` + `destroy(..., EXPLODE_BIT)` + `setTile(0)`；
//! - `destroy`（TntTile.h:48-56）：非客户端且 `(data & EXPLODE_BIT) == 1` → 生成 `PrimedTnt` + `level->addEntity` +
//!   `playSound(tnt, "random.fuse", 1, 1.0f)`；
//! - `wasExploded`（TntTile.h:38-44）：生成 `PrimedTnt`（`life = level->random.nextInt(life/4) + life/8`）并 `addEntity`。
//!
//! 差异登记：
//! - `neighborChanged`（TntTile.h:29-36，红石信号 `Tile::isSignalSource` / `Level::hasNeighborSignal`）未移植 →
//!   不建模（Level 无 `Tile::neighborChanged` 分发基础设施）；
//! - `level->addEntity` → `Level.add_primed_tnt`（无 `entityAdded` 的 AddEntityPacket 广播，后续卡）；
//! - `playSound` 服务端无监听者 → no-op（`Tile::use` 的其余方块分发同样未移植，本模块只覆盖 TNT）；
//! - `getResourceCount`=1 已在 `tile_drop::player_destroy` 的通用掉落路径覆盖（TNT 掉落本身）。

use crate::entity::primed_tnt::PrimedTnt;
use crate::level::Level;
use mc_core::random::Random;

/// 源 `Tile::tnt`（`Tile.cpp` `new TntTile(46, 8)`）。
pub const TNT_TILE_ID: i32 = 46;
/// 源 `TntTile::EXPLODE_BIT`（TntTile.h:15）。
pub const EXPLODE_BIT: i32 = 1;
/// 源 `Item::flintAndSteel->id`（Item.cpp:171 `new FlintAndSteelItem(3)` + 256）。
pub const FLINT_AND_STEEL_ID: i32 = 259;

/// 源 `TntTile::destroy(Level* level, int x, int y, int z, int data)`（TntTile.h:48-56）。
/// `random` 等价 `new PrimedTnt` 的 `Mth::random()`（随机初速度）。
pub fn destroy(level: &mut Level, x: i32, y: i32, z: i32, data: i32, random: &mut Random) {
    if level.is_client_side {
        return;
    }
    if (data & EXPLODE_BIT) == 1 {
        let tnt = PrimedTnt::new_at(
            &level.counter,
            x as f32 + 0.5,
            y as f32 + 0.5,
            z as f32 + 0.5,
            random,
        );
        level.add_primed_tnt(tnt);
        // 源 `level->playSound(tnt, "random.fuse", 1, 1.0f)`：服务端无监听者 → no-op（差异登记）
    }
}

/// 源 `TntTile::wasExploded(Level* level, int x, int y, int z)`（TntTile.h:38-44）。
/// `mth_random` 等价 `new PrimedTnt` 的 `Mth::random()`；`level_random` 等价 `level->random`
/// （`Explosion::finalize_explosion` 内 `level.random` 被借出为局部 rng，故显式传入）。
pub fn was_exploded(
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    mth_random: &mut Random,
    level_random: &mut Random,
) {
    let mut tnt = PrimedTnt::new_at(
        &level.counter,
        x as f32 + 0.5,
        y as f32 + 0.5,
        z as f32 + 0.5,
        mth_random,
    );
    tnt.life = level_random.next_int_bounded(tnt.life / 4) + tnt.life / 8;
    level.add_primed_tnt(tnt);
}

/// 源 `TntTile::use(Level* level, int x, int y, int z, Player* player)`（TntTile.h:58-66）：
/// `carried && carried->id == Item::flintAndSteel->id` → `carried->hurt(1)` → `destroy(..., EXPLODE_BIT)` →
/// `setTile(..., 0)` → true；否则 `super::use`（基类 false）。
pub fn use_tile(
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    player_idx: usize,
    random: &mut Random,
) -> bool {
    let Some(mut carried) = level.entities[player_idx].inventory.get_selected() else {
        return false;
    };
    if carried.id != FLINT_AND_STEEL_ID {
        return false;
    }
    carried.hurt(1);
    level.entities[player_idx].set_carried_item(Some(carried));
    destroy(level, x, y, z, EXPLODE_BIT, random);
    level.set_tile(x, y, z, 0);
    true
}
