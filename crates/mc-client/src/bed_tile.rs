//! 床位解码与休眠判定（源 world/level/tile/BedTile.cpp）。
//! 对应 PORT-CLIENT-097：床头标志、方向偏移、休眠距离判定。

pub const HEAD_PIECE_DATA: i32 = 0x8;

/// 源 HEAD_DIRECTION_OFFSETS[4][2]。
pub const HEAD_DIRECTION_OFFSETS: [[i32; 2]; 4] = [[0, 1], [-1, 0], [0, -1], [1, 0]];

pub fn is_head_piece(data: i32) -> bool {
    (data & HEAD_PIECE_DATA) != 0
}

pub fn bed_direction(data: i32) -> i32 {
    data & 3
}

/// 床头方块坐标（源 use 里按方向和床头标志修正）。
pub fn head_position(data: i32, x: i32, y: i32, z: i32) -> (i32, i32, i32) {
    if is_head_piece(data) {
        return (x, y, z);
    }
    let dir = bed_direction(data) as usize;
    let off = HEAD_DIRECTION_OFFSETS[dir];
    (x + off[0], y, z + off[1])
}

/// 源 use 的休眠校验：至少 2 个坐标相同且三轴最大距离 < 3。
pub fn can_stop_sleeping(bed: (i32, i32, i32), player: (i32, i32, i32)) -> bool {
    let mut dimensions_match = 0;
    if player.0 == bed.0 {
        dimensions_match += 1;
    }
    if player.1 == bed.1 {
        dimensions_match += 1;
    }
    if player.2 == bed.2 {
        dimensions_match += 1;
    }
    let mut max_distance = (player.0 - bed.0).abs();
    max_distance = max_distance.max((player.1 - bed.1).abs());
    max_distance = max_distance.max((player.2 - bed.2).abs());
    dimensions_match >= 2 && max_distance < 3
}
