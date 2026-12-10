//! 楼梯内角形状（源 world/level/tile/StairTile.cpp 的 setInnerPieceShape）。
//! 对应 PORT-CLIENT-089：内角补块的 4 方向分支。

use crate::stairs_shape::{DIR_EAST, DIR_NORTH, DIR_SOUTH, DIR_WEST, UPSIDEDOWN_BIT};

/// setInnerPieceShape 结果。has_inner 为假时 shape 不变。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InnerShape {
    pub west: f32,
    pub bottom: f32,
    pub north: f32,
    pub east: f32,
    pub top: f32,
    pub south: f32,
    pub has_inner: bool,
}

pub fn stairs_inner_shape(
    data: i32,
    front_is_stairs: bool,
    front_data: i32,
    lock_front: bool,
    lock_back: bool,
) -> InnerShape {
    let dir = data & 0x3;

    let mut bottom = 0.5f32;
    let mut top = 1.0f32;
    if (data & UPSIDEDOWN_BIT) != 0 {
        bottom = 0.0;
        top = 0.5;
    }

    let mut west = 0.0f32;
    let mut east = 0.5f32;
    let mut north = 0.5f32;
    let mut south = 1.0f32;
    let mut has_inner = false;

    let same_flip = (data & UPSIDEDOWN_BIT) == (front_data & UPSIDEDOWN_BIT);
    let can_merge = front_is_stairs && same_flip;
    let front_dir = front_data & 0x3;

    if dir == DIR_EAST {
        if can_merge && front_dir == DIR_NORTH && !lock_front {
            north = 0.0;
            south = 0.5;
            has_inner = true;
        } else if can_merge && front_dir == DIR_SOUTH && !lock_back {
            north = 0.5;
            south = 1.0;
            has_inner = true;
        }
    } else if dir == DIR_WEST {
        if can_merge {
            west = 0.5;
            east = 1.0;
            if front_dir == DIR_NORTH && !lock_front {
                north = 0.0;
                south = 0.5;
                has_inner = true;
            } else if front_dir == DIR_SOUTH && !lock_back {
                north = 0.5;
                south = 1.0;
                has_inner = true;
            }
        }
    } else if dir == DIR_SOUTH {
        if can_merge {
            north = 0.0;
            south = 0.5;
            if front_dir == DIR_WEST && !lock_front {
                has_inner = true;
            } else if front_dir == DIR_EAST && !lock_back {
                west = 0.5;
                east = 1.0;
                has_inner = true;
            }
        }
    } else if dir == DIR_NORTH {
        if can_merge && front_dir == DIR_WEST && !lock_front {
            has_inner = true;
        } else if can_merge && front_dir == DIR_EAST && !lock_back {
            west = 0.5;
            east = 1.0;
            has_inner = true;
        }
    }

    InnerShape {
        west,
        bottom,
        north,
        east,
        top,
        south,
        has_inner,
    }
}
