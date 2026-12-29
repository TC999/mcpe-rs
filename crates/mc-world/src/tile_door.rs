//! 门方块交互（PORT-NET-100）：源 `world/level/tile/DoorTile.cpp:110-149` 的 `use` / `setOpen`。
//!
//! 差异登记：`setTilesDirty`（渲染/网络 dirty 通知）无渲染端 → no-op；
//! `levelEvent`（`LevelEvent::SOUND_OPEN_DOOR`）由网络层 `ServerSideNetworkHandler::level_event` 广播
//! （世界层无监听回环，对应 `Level.cpp:968-972` 的 `_listeners` 遍历）。

use crate::collision::door_composite_data;
use crate::level::Level;

/// 源 `Tile::door_wood`（Tile.cpp:215：`DoorTile(64, Material::wood)`）。
pub const DOOR_WOOD_ID: u8 = 64;
/// 源 `Tile::door_iron`（Tile.cpp:221：`DoorTile(71, Material::metal)`）。
pub const DOOR_IRON_ID: u8 = 71;
/// 源 `LevelEvent::SOUND_OPEN_DOOR`（LevelEvent.h:10）。
pub const SOUND_OPEN_DOOR: i32 = 1003;
/// 源 `DoorTile::C_OPEN_MASK`（DoorTile.h:22）。
pub const DOOR_C_OPEN_MASK: i32 = 4;
/// 源 `DoorTile::C_LOWER_DATA_MASK`（DoorTile.h:23）。
pub const DOOR_C_LOWER_DATA_MASK: i32 = 7;
/// 源 `DoorTile::C_IS_UPPER_MASK`（DoorTile.h:24）= `UPPER_BIT`。
pub const DOOR_C_IS_UPPER_MASK: i32 = 8;

/// 切换开/关位并写入下格（源 `DoorTile.cpp:115-122` / `:138-146` 的共享位运算）。
/// 返回被写入的下格坐标；`setData` 未产生变化时返回 `None`。
fn toggle(level: &mut Level, x: i32, y: i32, z: i32, composite: i32) -> Option<(i32, i32, i32)> {
    let lower_data = (composite & DOOR_C_LOWER_DATA_MASK) ^ DOOR_C_OPEN_MASK;
    let (lx, ly, lz) = if (composite & DOOR_C_IS_UPPER_MASK) == 0 {
        (x, y, z)
    } else {
        (x, y - 1, z)
    };
    // 源 `setTilesDirty(x, y, z, x, y, z)`（渲染脏标记）无渲染端 → no-op（差异登记）。
    if level.set_data(lx, ly, lz, lower_data) {
        Some((lx, ly, lz))
    } else {
        None
    }
}

/// 源 `DoorTile::use(Level*, int, int, int, Player*)`（DoorTile.cpp:110-126）。
///
/// 返回 `(handled, changed_lower_coord, play_open_sound)`：
/// - 铁门（`material == Material::metal`）：`return true`（不切换、不播声）；
/// - 木门：`composite = getCompositeData`；`lowerData = (composite & 7) ^ 4`；未上格写 `(x,y,z)`，
///   上格写 `(x, y-1, z)`（`setData`）；随后 `levelEvent(player, SOUND_OPEN_DOOR, x, y, z, 0)`（由调用方广播）；
/// - 非门方块：`(false, None, false)`。
pub fn use_tile(
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
) -> (bool, Option<(i32, i32, i32)>, bool) {
    let id = level.get_tile(x, y, z);
    if id == DOOR_IRON_ID as i32 {
        return (true, None, false);
    }
    if id != DOOR_WOOD_ID as i32 {
        return (false, None, false);
    }
    let composite = door_composite_data(&*level, x, y, z);
    let changed = toggle(level, x, y, z, composite);
    (true, changed, true)
}

/// 源 `DoorTile::setOpen(Level*, int, int, int, bool shouldOpen)`（DoorTile.cpp:133-149）。
/// `isOpen == shouldOpen` → 直接返回 `(None, false)`；否则切换数据并
/// `levelEvent(NULL, SOUND_OPEN_DOOR, x, y, z, 0)`。返回 `(changed_lower_coord, play_open_sound)`。
pub fn set_open(
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    should_open: bool,
) -> (Option<(i32, i32, i32)>, bool) {
    let composite = door_composite_data(&*level, x, y, z);
    let is_open = (composite & DOOR_C_OPEN_MASK) != 0;
    if is_open == should_open {
        return (None, false);
    }
    (toggle(level, x, y, z, composite), true)
}
