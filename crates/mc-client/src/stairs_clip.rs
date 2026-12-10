//! 楼梯碰撞射线选择（源 world/level/tile/StairTile.cpp 的 clip 与 DEAD_SPACES）。
//! 对应 PORT-CLIENT-090：DEAD_SPACES 表索引与最近命中选择。

use crate::stairs_shape::UPSIDEDOWN_BIT;

/// 源 DEAD_SPACES[8][2]。
pub const DEAD_SPACES: [[usize; 2]; 8] = [
    [2, 6],
    [3, 7],
    [2, 3],
    [6, 7],
    [0, 4],
    [1, 5],
    [0, 1],
    [4, 5],
];

/// 源 deadSpaces = DEAD_SPACES[dir + (upsideDown ? 4 : 0)]。
pub fn dead_spaces(data: i32) -> [usize; 2] {
    let dir = (data & 0x3) as usize;
    let upside_down = (data & UPSIDEDOWN_BIT) != 0;
    DEAD_SPACES[dir + if upside_down { 4 } else { 0 }]
}

/// 源选择逻辑：屏蔽 dead 两个索引，在剩余命中中选 (dist > closestDist) 的最大者，
/// 初始 closestDist = 0（故 dist 必须 > 0）。
pub fn select_clip(hits: &[(bool, f64); 8], dead: [usize; 2]) -> Option<usize> {
    let mut closest: Option<usize> = None;
    let mut closest_dist = 0.0f64;
    for (r, &(is_hit, dist)) in hits.iter().enumerate() {
        if r == dead[0] || r == dead[1] {
            continue;
        }
        if is_hit && dist > closest_dist {
            closest = Some(r);
            closest_dist = dist;
        }
    }
    closest
}
