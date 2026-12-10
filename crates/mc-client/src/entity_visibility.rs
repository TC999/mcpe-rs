//! 实体渲染可见性（源 `world/entity/Entity.cpp` 的 `shouldRender` 与 `world/phys/AABB.h` 的 `getSize`）。
//!
//! 对应 PORT-CLIENT-038：`shouldRender(cam)` 先算到相机的距离平方，再用
//! `shouldRenderAtSqrDistance(distance)` 判断是否应渲染（剔除依据）。

/// 源 `AABB` 的包围盒尺寸（`getSize`）：三轴跨度均值。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Aabb {
    pub x0: f32,
    pub y0: f32,
    pub z0: f32,
    pub x1: f32,
    pub y1: f32,
    pub z1: f32,
}

impl Aabb {
    /// 源 `AABB::getSize`（`AABB.h:153-158`）：`(xs+ys+zs)/3`。
    pub fn get_size(&self) -> f32 {
        let xs = self.x1 - self.x0;
        let ys = self.y1 - self.y0;
        let zs = self.z1 - self.z0;
        (xs + ys + zs) / 3.0
    }
}

/// 源 `Entity::shouldRender`（`Entity.cpp:727-734`）。
#[allow(clippy::too_many_arguments)]
pub fn should_render(
    cam_x: f32,
    cam_y: f32,
    cam_z: f32,
    x: f32,
    y: f32,
    z: f32,
    bb: &Aabb,
    view_scale: f32,
) -> bool {
    let xd = x - cam_x;
    let yd = y - cam_y;
    let zd = z - cam_z;
    let distance = xd * xd + yd * yd + zd * zd;
    should_render_at_sqr_distance(distance, bb, view_scale)
}

/// 源 `Entity::shouldRenderAtSqrDistance`（`Entity.cpp:737-742`）。
pub fn should_render_at_sqr_distance(distance: f32, bb: &Aabb, view_scale: f32) -> bool {
    let size = bb.get_size();
    let size = size * 64.0 * view_scale;
    distance < size * size
}
