//! 方块更新传播（源 world/level/Level.cpp 的 updateNeighborsAt/lightColumnChanged）。
//! 对应 PORT-CLIENT-112：6 邻居通知顺序、列范围交换。

/// 源 updateNeighborsAt 的邻居顺序：(-X, +X, -Y, +Y, -Z, +Z)。
pub const NEIGHBOR_OFFSETS: [(i32, i32, i32); 6] = [
    (-1, 0, 0),
    (1, 0, 0),
    (0, -1, 0),
    (0, 1, 0),
    (0, 0, -1),
    (0, 0, 1),
];

/// 源 updateNeighborsAt：按固定顺序返回 6 个邻居坐标。
pub fn neighbor_positions(x: i32, y: i32, z: i32) -> [(i32, i32, i32); 6] {
    let mut out = [(0, 0, 0); 6];
    for (i, (dx, dy, dz)) in NEIGHBOR_OFFSETS.iter().enumerate() {
        out[i] = (x + dx, y + dy, z + dz);
    }
    out
}

/// 源 lightColumnChanged 的 y 范围规范化：若 y0 > y1 则交换。
pub fn normalize_y_range(y0: i32, y1: i32) -> (i32, i32) {
    if y0 > y1 {
        (y1, y0)
    } else {
        (y0, y1)
    }
}

/// 源 neighborChanged 的早退条件。
pub fn neighbor_update_enabled(no_neighbor_update: bool, is_client_side: bool) -> bool {
    !(no_neighbor_update || is_client_side)
}
