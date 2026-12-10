//! 方块坐标包含判定（源 world/level/tile/Tile.cpp 的 containsX/Y/Z）。
//! 对应 PORT-CLIENT-061：坐标范围检查。

pub struct TileShape {
    pub xx0: f32,
    pub yy0: f32,
    pub zz0: f32,
    pub xx1: f32,
    pub yy1: f32,
    pub zz1: f32,
}

impl TileShape {
    pub fn contains_x(&self, v: (f32, f32, f32)) -> bool {
        v.1 >= self.yy0 && v.1 <= self.yy1 && v.2 >= self.zz0 && v.2 <= self.zz1
    }
    pub fn contains_y(&self, v: (f32, f32, f32)) -> bool {
        v.0 >= self.xx0 && v.0 <= self.xx1 && v.2 >= self.zz0 && v.2 <= self.zz1
    }
    pub fn contains_z(&self, v: (f32, f32, f32)) -> bool {
        v.0 >= self.xx0 && v.0 <= self.xx1 && v.1 >= self.yy0 && v.1 <= self.yy1
    }
}
