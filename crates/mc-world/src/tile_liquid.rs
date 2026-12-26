//! 源 `world/level/tile/LiquidTile.{h,cpp}` 的 onPlace / neighborChanged / updateLiquid，
//! 与 `LiquidTileStatic::setDynamic`（PORT-NET-116 · 4b-3c-5）。
//!
//! 源行为：
//! - `LiquidTile::onPlace`（LiquidTile.h:125-127）→ `updateLiquid`；
//! - `LiquidTile::neighborChanged`（:129-131）→ `updateLiquid`；
//! - `LiquidTileDynamic::onPlace`（LiquidTileDynamic.h:104-109）：`super::onPlace` +
//!   `if (getTile == id) addToTickNextTick(x,y,z,id,getTickDelay())`；
//! - `LiquidTileStatic::neighborChanged`（LiquidTileStatic.h:21-26）：`super::neighborChanged` +
//!   `if (getTile == id) setDynamic(level,x,y,z)`；
//! - `LiquidTileStatic::setDynamic`（:56-63）：`d = getData; noNeighborUpdate = true;
//!   setTileAndDataNoUpdate(x,y,z,id-1,d); setTilesDirty; addToTickNextTick(x,y,z,id-1,getTickDelay());
//!   noNeighborUpdate = false`；
//! - `LiquidTile::updateLiquid`（LiquidTile.h:163-183）：`if (getTile != id) return; if (material == lava) {`
//!   检查 z-1/z+1/x-1/x+1/y+1 的 `Material::water` → `data==0 → obsidian(49)`；`data <= 4 → stoneBrick(4)`；`fizz(x,y,z)` }`；
//! - `LiquidTile::getTickDelay`（:78-82）：water 5 / lava 30。
//!
//! 差异登记：
//! - `Material` 值相等无法区分 water/lava → 用 tile id 集合 water {8,9} / lava {10,11}（PORT-NET-114 已登记）；
//! - `fizz`（8 个 largesmoke 粒子）与音效属客户端表现 → 服务端 no-op；
//! - `setTilesDirty`（渲染脏标记）不建模；
//! - 源 `setDynamic` 用 `setTileAndDataNoUpdate`（无 onPlace/onRemove 钩子、无邻居更新；且源**不**调
//!   `sendTileUpdated` 广播）→ Rust 用 `set_tile_no_update` + `set_data`，**不**收集广播（同源）；
//! - `Level::noNeighborUpdate` 未建模：本模块 `set_dynamic` 使用 no-update API，无邻居调用可抑制（等价）；
//! - 源 `updateLiquid` 的 `getTile(x,y,z) != id` 检查：本函数以当前方块是否为 lava 材质替代
//!   （仅 lava 分支有行为；调用方传入的 id 与当前方块一致）。

use crate::level::Level;

/// 源 `Tile::water(8)/calmWater(9)/lava(10)/calmLava(11)`。
pub const fn is_liquid_tile(id: i32) -> bool {
    matches!(id, 8..=11)
}

/// water 材质方块：8/9。
pub const fn is_water_tile(id: i32) -> bool {
    matches!(id, 8 | 9)
}

/// lava 材质方块：10/11。
pub const fn is_lava_tile(id: i32) -> bool {
    matches!(id, 10 | 11)
}

/// 源 `Tile::obsidian->id`（Tile.cpp:201；`new ObsidianTile(49, 37, false)`）。
pub const OBSIDIAN_ID: i32 = 49;
/// 源 `Tile::stoneBrick->id`（Tile.cpp:164；`new Tile(4, 16, Material::stone)`）。
pub const STONE_BRICK_ID: i32 = 4;

/// 源 `LiquidTile::getTickDelay`（LiquidTile.h:78-82）：water 5 / lava 30。
pub fn tick_delay(id: i32) -> i32 {
    if is_lava_tile(id) {
        30
    } else {
        5
    }
}

/// 源 `LiquidTile::updateLiquid`（LiquidTile.h:163-183）：仅 lava 材质有行为——
/// 5 邻（z-1/z+1/x-1/x+1/y+1；源 y-1 被注释 `// NM`）存在 water → `data==0` → obsidian(49)；
/// `data <= 4` → stoneBrick(4)；随后 `fizz`（仅粒子）。
pub fn update_liquid(level: &mut Level, x: i32, y: i32, z: i32) {
    let id = level.get_tile(x, y, z);
    if !is_lava_tile(id) {
        return;
    }
    let water = is_water_tile(level.get_tile(x, y, z - 1))
        || is_water_tile(level.get_tile(x, y, z + 1))
        || is_water_tile(level.get_tile(x - 1, y, z))
        || is_water_tile(level.get_tile(x + 1, y, z))
        || is_water_tile(level.get_tile(x, y + 1, z));
    if !water {
        return;
    }
    let data = level.get_data(x, y, z);
    let converted = if data == 0 {
        level.set_tile(x, y, z, OBSIDIAN_ID)
    } else if data <= 4 {
        level.set_tile(x, y, z, STONE_BRICK_ID)
    } else {
        false
    };
    if converted {
        // 源 `setTile` → `tileUpdated` → 监听者 `tileChanged` → `ServerSideNetworkHandler` 广播 `UpdateBlock`。
        level.pending_tile_changes.push((x, y, z));
    }
    // 源 `fizz(level, x, y, z)`：8 个 largesmoke 粒子 + 音效（客户端表现）→ 服务端 no-op（差异登记）。
}

/// 源 `LiquidTile::onPlace`（LiquidTile.h:125-127）+ `LiquidTileDynamic::onPlace`
/// （LiquidTileDynamic.h:104-109）：`super::onPlace`（updateLiquid）+ 仅 dynamic（8/10）在
/// `getTile == id` 时 `addToTickNextTick(x,y,z,id,getTickDelay())`。
pub fn on_place(level: &mut Level, x: i32, y: i32, z: i32, id: i32) {
    update_liquid(level, x, y, z);
    if matches!(id, 8 | 10) && level.get_tile(x, y, z) == id {
        level.add_to_tick_next_tick(x, y, z, id, tick_delay(id));
    }
}

/// 源 `LiquidTile::neighborChanged`（LiquidTile.h:129-131，updateLiquid）+
/// `LiquidTileStatic::neighborChanged`（LiquidTileStatic.h:21-26）：静态（9/11）仍为 id 时 `setDynamic`。
pub fn neighbor_changed(level: &mut Level, x: i32, y: i32, z: i32, id: i32) {
    update_liquid(level, x, y, z);
    if matches!(id, 9 | 11) && level.get_tile(x, y, z) == id {
        set_dynamic(level, x, y, z, id);
    }
}

/// 源 `LiquidTileStatic::setDynamic`（LiquidTileStatic.h:56-63）：
/// `d = getData; noNeighborUpdate = true; setTileAndDataNoUpdate(x,y,z, id-1, d); setTilesDirty;
/// addToTickNextTick(x,y,z, id-1, getTickDelay()); noNeighborUpdate = false`。
///
/// Rust：`set_tile_no_update`（写方块 + data 清零）+ `set_data(d)` 等价 `setTileAndDataNoUpdate`；
/// 不触发 onPlace/onRemove 钩子与邻居更新；源不调 `sendTileUpdated` → 不收集广播。
fn set_dynamic(level: &mut Level, x: i32, y: i32, z: i32, id: i32) {
    let d = level.get_data(x, y, z);
    level.set_tile_no_update(x, y, z, id - 1);
    level.set_data(x, y, z, d);
    level.add_to_tick_next_tick(x, y, z, id - 1, tick_delay(id));
}
