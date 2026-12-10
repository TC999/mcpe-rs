//! 挂画放置（源 world/item/HangingEntityItem.cpp）。
//! 对应 PORT-CLIENT-044：上下方向失败、FACING_DIRECTION 映射、survives 分支、物品消耗。

pub const FACE_DOWN: i32 = 0;
pub const FACE_UP: i32 = 1;
/// 源 Direction::FACING_DIRECTION（face 2=北、3=南、4=西、5=东；0/1 未定义）。
pub fn facing_dir(face: i32) -> Option<i32> {
    match face {
        2 => Some(2),
        3 => Some(3),
        4 => Some(4),
        5 => Some(5),
        _ => None,
    }
}

pub fn hanging_use_on(face: i32, survives: bool) -> (bool, bool) {
    let Some(_dir) = facing_dir(face) else {
        return (false, false);
    };
    if !survives {
        return (true, false);
    }
    // survives 时客户端删除实体但服务端添加；两者均消耗
    (true, true)
}
