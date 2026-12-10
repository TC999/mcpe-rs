//! 方块实体渲染调度（源 client/renderer/tileentity/TileEntityRenderDispatcher.cpp）。
//! 对应 PORT-CLIENT-110：玩家插值准备、64 格距离剔除、偏移后坐标。

/// 源 prepare 的插值结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPrep {
    pub player_rot_y: f32,
    pub player_rot_x: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// 源 prepare：6 个字段各自 old + (new - old)·a。
pub fn prepare(
    rot_y: (f32, f32),
    rot_x: (f32, f32),
    pos: ((f32, f32), (f32, f32), (f32, f32)),
    a: f32,
) -> CameraPrep {
    CameraPrep {
        player_rot_y: rot_y.0 + (rot_y.1 - rot_y.0) * a,
        player_rot_x: rot_x.0 + (rot_x.1 - rot_x.0) * a,
        x: pos.0 .0 + (pos.0 .1 - pos.0 .0) * a,
        y: pos.1 .0 + (pos.1 .1 - pos.1 .0) * a,
        z: pos.2 .0 + (pos.2 .1 - pos.2 .0) * a,
    }
}

/// 源 distanceToSqr：实体到相机位置的平方距离。
pub fn tile_distance_to_sqr(entity: (f32, f32, f32), cam: (f32, f32, f32)) -> f32 {
    let xd = entity.0 - cam.0;
    let yd = entity.1 - cam.1;
    let zd = entity.2 - cam.2;
    xd * xd + yd * yd + zd * zd
}

/// 源 render 的 64 格剔除阈值（严格小于）。
pub const TILE_RENDER_RADIUS_SQR: f32 = 64.0 * 64.0;

/// 源 render 是否渲染该方块实体。
pub fn should_render_tile(entity: (f32, f32, f32), cam: (f32, f32, f32)) -> bool {
    tile_distance_to_sqr(entity, cam) < TILE_RENDER_RADIUS_SQR
}

/// 源 render 的偏移后坐标：entity - offset。
pub fn tile_render_pos(entity: (f32, f32, f32), offset: (f32, f32, f32)) -> (f32, f32, f32) {
    (
        entity.0 - offset.0,
        entity.1 - offset.1,
        entity.2 - offset.2,
    )
}
