//! BedTile 辅助（PORT-NET-077）：源 `world/level/tile/BedTile.cpp`。
//!
//! - 朝向偏移表 `HEAD_DIRECTION_OFFSETS`（:8-13）与 `DirectionalTile::getDirection`（DirectionalTile.h:9-11）；
//! - `isHeadPiece`/`isOccupied`（:207-213）、`setOccupied`（:93-101）→ `Level::setData`；
//! - `findStandUpPosition`（:165-187）：床边站立位置搜索（`isSolidBlockingTile` + `isEmptyTile`）。

use crate::level::Level;

/// 源 `Tile::bed` id（Tile.cpp initTiles）。
pub const BED_TILE_ID: u8 = 26;
/// 源 `BedTile::HEAD_PIECE_DATA`（BedTile.h:12）。
pub const HEAD_PIECE_DATA: i32 = 0x8;
/// 源 `BedTile::OCCUPIED_DATA`（BedTile.h:13）。
pub const OCCUPIED_DATA: i32 = 0x4;
/// 源 `BedTile::HEAD_DIRECTION_OFFSETS`（BedTile.cpp:8-13）。
pub const HEAD_DIRECTION_OFFSETS: [(i32, i32); 4] = [(0, 1), (-1, 0), (0, -1), (1, 0)];

/// 源 `DirectionalTile::getDirection(data)`（DirectionalTile.h:9-11）：`data & 3`。
pub fn direction(data: i32) -> i32 {
    data & 3
}

/// 源 `BedTile::isHeadPiece(data)`（BedTile.cpp:207-209）。
pub fn is_head_piece(data: i32) -> bool {
    (data & HEAD_PIECE_DATA) != 0
}

/// 源 `BedTile::isOccupied(data)`（BedTile.cpp:211-213）。
pub fn is_occupied(data: i32) -> bool {
    (data & OCCUPIED_DATA) != 0
}

/// 源 `BedTile::setOccupied(Level*, x, y, z, bool)`（BedTile.cpp:93-101）：
/// 读 data → 置/清 OCCUPIED_DATA → `level->setData(x, y, z, data)`。
pub fn set_occupied(level: &mut Level, x: i32, y: i32, z: i32, occupied: bool) {
    let mut data = level.get_data(x, y, z);
    if occupied {
        data |= OCCUPIED_DATA;
    } else {
        data &= !OCCUPIED_DATA;
    }
    level.set_data(x, y, z, data);
}

/// 源 `BedTile::findStandUpPosition(Level*, x, y, z, skipCount, Pos&)`（BedTile.cpp:165-187）。
///
/// 返回找到的站立坐标 `(x, y, z)`；未找到返回 `None`（源返回 false 且不改 position）。
pub fn find_stand_up_position(
    level: &Level,
    x: i32,
    y: i32,
    z: i32,
    mut skip_count: i32,
) -> Option<(i32, i32, i32)> {
    let data = level.get_data(x, y, z);
    let dir = direction(data) as usize;
    let (ox, oz) = HEAD_DIRECTION_OFFSETS[dir];
    for step in 0..=1 {
        let start_x = x - ox * step - 1;
        let start_z = z - oz * step - 1;
        let end_x = start_x + 2;
        let end_z = start_z + 2;
        for stand_x in start_x..=end_x {
            for stand_z in start_z..=end_z {
                if level.is_solid_blocking_tile(stand_x, y - 1, stand_z)
                    && level.get_tile(stand_x, y, stand_z) == 0
                    && level.get_tile(stand_x, y + 1, stand_z) == 0
                {
                    if skip_count > 0 {
                        skip_count -= 1;
                        continue;
                    }
                    return Some((stand_x, y, stand_z));
                }
            }
        }
    }
    None
}
