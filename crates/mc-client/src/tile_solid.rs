//! 方块碰撞判定（源 world/level/Level.cpp）。
//! 对应 PORT-CLIENT-049：isSolidBlockingTile、isSolidRenderTile、extinguishFire 坐标偏移。

pub fn is_solid_blocking_tile(tile: Option<(bool, bool)>) -> bool {
    match tile {
        None => false,
        Some((solid_blocking, cube_shaped)) => solid_blocking && cube_shaped,
    }
}

pub fn is_solid_render_tile(tile: Option<bool>) -> bool {
    tile.unwrap_or(false)
}

/// 源 extinguishFire 的面坐标偏移（face: 0 下、1 上、2 北、3 南、4 西、5 东）。
pub fn extinguish_offset(face: i32) -> (i32, i32, i32) {
    match face {
        0 => (0, -1, 0),
        1 => (0, 1, 0),
        2 => (0, 0, -1),
        3 => (0, 0, 1),
        4 => (-1, 0, 0),
        _ => (1, 0, 0),
    }
}
