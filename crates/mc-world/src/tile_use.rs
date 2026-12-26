//! `Tile::use` 子集（PORT-NET-101）：活板门（TrapDoorTile，id 96）与栅栏门（FenceGateTile，id 107）。
//! 门的 `use`/`setOpen` 见 `tile_door.rs`（PORT-NET-100）。
//!
//! 差异登记：`setTilesDirty` 无渲染端 → no-op；`levelEvent(SOUND_OPEN_DOOR)` 由网络层
//! `ServerSideNetworkHandler::level_event` 广播（世界层无监听回环）；
//! `TrapDoorTile::neighborChanged`（脱落掉落 / 红石信号开关）与 `FenceGateTile` 其它覆写未移植。

use crate::level::Level;

/// 源 `Tile::trapdoor`（Tile.cpp:240：`TrapDoorTile(96, Material::wood)`）。
pub const TRAPDOOR_ID: u8 = 96;
/// 源 `Tile::fenceGate`（Tile.cpp:247：`FenceGateTile(107, 4)`）。
pub const FENCE_GATE_ID: u8 = 107;
/// 源 `TrapDoorTile` / `FenceGateTile` 的 `OPEN_BIT`（FenceGateTile.h:22；TrapDoor 同 bit 4）。
pub const GATE_OPEN_BIT: i32 = 4;
/// 源 `FenceGateTile::DIRECTION_MASK`（FenceGateTile.h:21）。
pub const FENCE_GATE_DIRECTION_MASK: i32 = 3;

/// 源 `TrapDoorTile::use(Level*, int, int, int, Player*)`（TrapDoorTile.cpp:65-73）。
/// `if (material == Material::metal) return true;`（0.6.1 仅木质活板门 96；金属判定按 id 由调用方保证）→
/// `data ^= 4`（`setData`）；返回 `(handled, changed, play_sound)`，`play_sound` 对应
/// `levelEvent(player, SOUND_OPEN_DOOR, x,y,z, 0)`。
pub fn trapdoor_use(
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
) -> (bool, Option<(i32, i32, i32)>, bool) {
    if level.get_tile(x, y, z) != TRAPDOOR_ID as i32 {
        return (false, None, false);
    }
    let data = level.get_data(x, y, z);
    let changed = if level.set_data(x, y, z, data ^ GATE_OPEN_BIT) {
        Some((x, y, z))
    } else {
        None
    };
    (true, changed, true)
}

/// 源 `TrapDoorTile::setOpen(Level*, int, int, int, bool)`（TrapDoorTile.cpp:75-84）。
/// `wasOpen == shouldOpen` → 直接返回；否则 `data ^= 4` 并 `levelEvent(NULL, SOUND_OPEN_DOOR, ...)`。
pub fn trapdoor_set_open(
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    should_open: bool,
) -> (Option<(i32, i32, i32)>, bool) {
    let data = level.get_data(x, y, z);
    let was_open = (data & GATE_OPEN_BIT) > 0;
    if was_open == should_open {
        return (None, false);
    }
    let changed = if level.set_data(x, y, z, data ^ GATE_OPEN_BIT) {
        Some((x, y, z))
    } else {
        None
    };
    (changed, true)
}

/// 源 `FenceGateTile::use(Level*, int, int, int, Player*)`（FenceGateTile.h:70-87）。
/// 已开 → `data & ~4`；否则 `dir = ((floor(yRot*4/360 + 0.5) & 3) % 4)`；若原方向 == `(dir+2)%4` →
/// 方向改为 `dir`；然后 `data | 4`。总是 `levelEvent(player, SOUND_OPEN_DOOR, x,y,z,0)` 并返回 true。
pub fn fence_gate_use(
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    y_rot: f32,
) -> (bool, Option<(i32, i32, i32)>, bool) {
    if level.get_tile(x, y, z) != FENCE_GATE_ID as i32 {
        return (false, None, false);
    }
    let data = level.get_data(x, y, z);
    let new_data = if (data & GATE_OPEN_BIT) != 0 {
        data & !GATE_OPEN_BIT
    } else {
        let dir = (mth_floor(y_rot * 4.0 / 360.0 + 0.5) & 3) % 4;
        let current = data & FENCE_GATE_DIRECTION_MASK;
        let mut d = data;
        if current == (dir + 2) % 4 {
            // 源 `data = dir`（方向位整体替换；关闭态 data 仅含方向位）
            d = dir;
        }
        d | GATE_OPEN_BIT
    };
    let changed = if level.set_data(x, y, z, new_data) {
        Some((x, y, z))
    } else {
        None
    };
    (true, changed, true)
}

/// 源 `Mth::floor(float)`（Mth.h）：`.floor() as i32`。
fn mth_floor(v: f32) -> i32 {
    v.floor() as i32
}

/// `Tile::use` 统一子集入口：活板门 96 / 栅栏门 107（其余 → `(false, None, false)`）。
/// `y_rot` 为玩家 `yRot`（仅栅栏门使用）。
pub fn use_tile(
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    y_rot: f32,
) -> (bool, Option<(i32, i32, i32)>, bool) {
    match level.get_tile(x, y, z) {
        id if id == TRAPDOOR_ID as i32 => trapdoor_use(level, x, y, z),
        id if id == FENCE_GATE_ID as i32 => fence_gate_use(level, x, y, z, y_rot),
        _ => (false, None, false),
    }
}
