//! 门的方向计算与放置判定（源 world/item/DoorItem.h）。
//! 对应 PORT-CLIENT-042：dir 计算、useOn 的 UP 面/可放置判定、place 的翻门判定。

pub const DOOR_WOOD: i32 = 64;
pub const DOOR_IRON: i32 = 71;
pub const FACING_UP: i32 = 1;

pub fn door_dir(y_rot: f32) -> i32 {
    (((y_rot + 180.0) * 4.0 / 360.0 - 0.5).floor() as i32) & 3
}

pub fn place_door(
    dir: i32,
    xra: i32,
    zra: i32,
    solid_left: i32,
    solid_right: i32,
    door_left: bool,
    door_right: bool,
) -> bool {
    let _ = (dir, xra, zra);
    (door_left && !door_right) || solid_right > solid_left
}

pub fn door_axis(dir: i32) -> (i32, i32) {
    match dir {
        0 => (0, 1),
        1 => (-1, 0),
        2 => (0, -1),
        _ => (1, 0),
    }
}

pub fn door_use_on(face: i32, is_wood: bool, may_place: bool, y_rot: f32) -> Option<i32> {
    if face != FACING_UP {
        return None;
    }
    if !may_place {
        return None;
    }
    let _ = y_rot;
    let tile = if is_wood { DOOR_WOOD } else { DOOR_IRON };
    Some(tile)
}

pub fn door_data(dir: i32, flip: bool) -> (i32, i32) {
    (dir, 8 | flip as i32)
}
