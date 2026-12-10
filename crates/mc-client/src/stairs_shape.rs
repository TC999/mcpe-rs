//! 楼梯台阶形状（源 world/level/tile/StairTile.cpp 的 setStepShape）。
//! 对应 PORT-CLIENT-086：方向分支、倒置位、相邻楼梯转角合并。

pub const UPSIDEDOWN_BIT: i32 = 4;
pub const DIR_EAST: i32 = 0;
pub const DIR_WEST: i32 = 1;
pub const DIR_SOUTH: i32 = 2;
pub const DIR_NORTH: i32 = 3;

/// setStepShape 的结果（源 setShape 参数 + checkInnerPiece）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepShape {
    pub west: f32,
    pub bottom: f32,
    pub north: f32,
    pub east: f32,
    pub top: f32,
    pub south: f32,
    pub check_inner_piece: bool,
}

/// 相邻楼梯上下文。lock_front 对应 backDir==NORTH（东西向）或 WEST（南北向）的那侧 lock；
/// lock_back 对应 backDir==SOUTH 或 EAST。
pub fn stairs_step_shape(
    data: i32,
    back_is_stairs: bool,
    back_data: i32,
    lock_front: bool,
    lock_back: bool,
) -> StepShape {
    let dir = data & 0x3;

    let mut bottom = 0.5f32;
    let mut top = 1.0f32;
    if (data & UPSIDEDOWN_BIT) != 0 {
        bottom = 0.0;
        top = 0.5;
    }

    let mut west = 0.0f32;
    let mut east = 1.0f32;
    let mut north = 0.0f32;
    let mut south = 0.5f32;

    let mut check_inner_piece = true;

    let same_flip = (data & UPSIDEDOWN_BIT) == (back_data & UPSIDEDOWN_BIT);
    let can_merge = back_is_stairs && same_flip;
    let back_dir = back_data & 0x3;

    if dir == DIR_EAST {
        west = 0.5;
        south = 1.0;
        if can_merge {
            if back_dir == DIR_NORTH && !lock_front {
                south = 0.5;
                check_inner_piece = false;
            } else if back_dir == DIR_SOUTH && !lock_back {
                north = 0.5;
                check_inner_piece = false;
            }
        }
    } else if dir == DIR_WEST {
        east = 0.5;
        south = 1.0;
        if can_merge {
            if back_dir == DIR_NORTH && !lock_front {
                south = 0.5;
                check_inner_piece = false;
            } else if back_dir == DIR_SOUTH && !lock_back {
                north = 0.5;
                check_inner_piece = false;
            }
        }
    } else if dir == DIR_SOUTH {
        north = 0.5;
        south = 1.0;
        if can_merge {
            if back_dir == DIR_WEST && !lock_front {
                east = 0.5;
                check_inner_piece = false;
            } else if back_dir == DIR_EAST && !lock_back {
                west = 0.5;
                check_inner_piece = false;
            }
        }
    } else if dir == DIR_NORTH {
        // 源此分支不设初始 north/south（保持 0 / 0.5）。
        if can_merge {
            if back_dir == DIR_WEST && !lock_front {
                east = 0.5;
                check_inner_piece = false;
            } else if back_dir == DIR_EAST && !lock_back {
                west = 0.5;
                check_inner_piece = false;
            }
        }
    }

    StepShape {
        west,
        bottom,
        north,
        east,
        top,
        south,
        check_inner_piece,
    }
}
