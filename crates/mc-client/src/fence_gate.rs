//! 栅栏门开合（源 world/level/tile/FenceGateTile.h）。
//! 对应 PORT-CLIENT-088：开合状态、朝向、AABB、使用时的方向修正。

use mc_core::mth;

pub const DIRECTION_MASK: i32 = 3;
pub const OPEN_BIT: i32 = 4;

/// Direction 常量（注意与 StairTile 的 DIR_* 编号不同）。
pub const DIRECTION_SOUTH: i32 = 0;
pub const DIRECTION_WEST: i32 = 1;
pub const DIRECTION_NORTH: i32 = 2;
pub const DIRECTION_EAST: i32 = 3;

pub fn is_open(data: i32) -> bool {
    (data & OPEN_BIT) != 0
}

pub fn get_direction(data: i32) -> i32 {
    data & DIRECTION_MASK
}

/// 源 getAABB：打开时无碰撞盒（None）；否则按朝向 6/16..10/16，高度 1.5。
pub fn fence_gate_aabb(data: i32) -> Option<(f32, f32, f32, f32, f32, f32)> {
    if is_open(data) {
        return None;
    }
    if data == DIRECTION_NORTH || data == DIRECTION_SOUTH {
        Some((0.0, 0.0, 6.0 / 16.0, 1.0, 1.5, 10.0 / 16.0))
    } else {
        Some((6.0 / 16.0, 0.0, 0.0, 10.0 / 16.0, 1.5, 1.0))
    }
}

/// 源 setPlacedBy / use 里的方向计算：dir = ((floor(yRot*4/360 + 0.5)) & 3) % 4。
pub fn player_direction(y_rot: f32) -> i32 {
    (mth::floor(y_rot * 4.0 / 360.0 + 0.5) & 3) % 4
}

/// 源 use：返回新的 data。
pub fn fence_gate_use(data: i32, y_rot: f32) -> i32 {
    if is_open(data) {
        return data & !OPEN_BIT;
    }
    let dir = player_direction(y_rot);
    let current = get_direction(data);
    let mut new_data = data;
    if current == ((dir + 2) % 4) {
        new_data = dir;
    }
    new_data | OPEN_BIT
}
