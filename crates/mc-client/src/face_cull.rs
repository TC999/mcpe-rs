//! 方块面剔除（源 world/level/tile/Tile.cpp 的 shouldRenderFace）。
//! 对应 PORT-CLIENT-068：世界边界、形状偏移、相邻方块渲染判定。

pub struct FaceQuery {
    /// 相邻坐标（x,y,z）。
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// 本方块形状偏移。
    pub xx0: f32,
    pub yy0: f32,
    pub zz0: f32,
    pub xx1: f32,
    pub yy1: f32,
    pub zz1: f32,
    /// 相邻方块：None 表示空；Some((id, is_solid_render))。
    pub neighbor: Option<(i32, bool)>,
}

pub const TILE_TOP_SNOW: i32 = 78;

pub fn should_render_face(q: &FaceQuery, face: i32) -> bool {
    if face == 0 && q.y == -1 {
        return false;
    }
    if face == 2 && q.z == -1 {
        return false;
    }
    if face == 3 && q.z == 256 {
        return false;
    }
    if face == 4 && q.x == -1 {
        return false;
    }
    if face == 5 && q.x == 256 {
        return false;
    }
    if face == 0 && q.yy0 > 0.0 {
        return true;
    }
    if face == 1 && q.yy1 < 1.0 {
        return true;
    }
    if face == 2 && q.zz0 > 0.0 {
        return true;
    }
    if face == 3 && q.zz1 < 1.0 {
        return true;
    }
    if face == 4 && q.xx0 > 0.0 {
        return true;
    }
    if face == 5 && q.xx1 < 1.0 {
        return true;
    }
    let Some((id, solid_render)) = q.neighbor else {
        return true;
    };
    if face == 1 && id == TILE_TOP_SNOW {
        return false;
    }
    !solid_render
}
