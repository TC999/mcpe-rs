#![allow(clippy::collapsible_if, clippy::eq_op)]
//! 射线拾取（PORT-WORLD-023）。
//!
//! # 范围
//!
//! 复刻 `Level::clip`（`Level.cpp:849-954`）体素 DDA、`Tile::clip`（`Tile.cpp:398-452`）
//! AABB 线相交、`Vec3::clipX/Y/Z`（`Vec3.h:133-173`）与 `HitResult`（`HitResult.h`）。

use crate::phys::vec3::Vec3;

/// 命中类型（`HitResult.h:9-13`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitType {
    Tile,
    Entity,
    NoHit,
}

/// 源 `HitResult`（`HitResult.h:15-32`）。
#[derive(Debug, Clone)]
pub struct HitResult {
    pub hit_type: HitType,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub face: i32,
    pub pos: Vec3,
    /// 源 indirectHit：站上方块未直视的间接命中（本卡恒 false，交互卡使用）。
    pub indirect_hit: bool,
}

impl Default for HitResult {
    fn default() -> Self {
        HitResult {
            hit_type: HitType::NoHit,
            x: 0,
            y: 0,
            z: 0,
            face: 0,
            pos: Vec3::new(0.0, 0.0, 0.0),
            indirect_hit: false,
        }
    }
}

impl HitResult {
    /// 源 `HitResult(int, int, int, int, const Vec3&)`。
    pub fn tile(x: i32, y: i32, z: i32, f: i32, pos: Vec3) -> Self {
        HitResult {
            hit_type: HitType::Tile,
            x,
            y,
            z,
            face: f,
            pos,
            indirect_hit: false,
        }
    }

    /// 源 `isHit`（`:25`）。
    pub fn is_hit(&self) -> bool {
        self.hit_type != HitType::NoHit
    }
}

/// 源 `Vec3::clipX`（`Vec3.h:133-145`）：x=xt 平面与线段 a→b 的交点。
///
/// **阈值是平方** `xd*xd < 1e-7`（非 |xd| < ε），忠实源写法。
pub fn vec3_clip_x(a: &Vec3, b: &Vec3, xt: f32) -> Option<Vec3> {
    let xd = b.x - a.x;
    let yd = b.y - a.y;
    let zd = b.z - a.z;

    if xd * xd < 0.0000001 {
        return None;
    }

    let d = (xt - a.x) / xd;
    if d < 0.0 || d > 1.0 {
        return None;
    }

    Some(Vec3::new(a.x + xd * d, a.y + yd * d, a.z + zd * d))
}

/// 源 `Vec3::clipY`（`Vec3.h:147-159`）。
pub fn vec3_clip_y(a: &Vec3, b: &Vec3, yt: f32) -> Option<Vec3> {
    let xd = b.x - a.x;
    let yd = b.y - a.y;
    let zd = b.z - a.z;

    if yd * yd < 0.0000001 {
        return None;
    }

    let d = (yt - a.y) / yd;
    if d < 0.0 || d > 1.0 {
        return None;
    }

    Some(Vec3::new(a.x + xd * d, a.y + yd * d, a.z + zd * d))
}

/// 源 `Vec3::clipZ`（`Vec3.h:161-173`）。
pub fn vec3_clip_z(a: &Vec3, b: &Vec3, zt: f32) -> Option<Vec3> {
    let xd = b.x - a.x;
    let yd = b.y - a.y;
    let zd = b.z - a.z;

    if zd * zd < 0.0000001 {
        return None;
    }

    let d = (zt - a.z) / zd;
    if d < 0.0 || d > 1.0 {
        return None;
    }

    Some(Vec3::new(a.x + xd * d, a.y + yd * d, a.z + zd * d))
}

/// Level::clip 所需的世界查询（源依赖 Level 的 getTile/getData 与 Tile 属性）。
pub trait ClipLevel {
    /// 源 `Level::getTile`。
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32;
    /// 源 `Level::getData`。
    fn get_data(&self, x: i32, y: i32, z: i32) -> i32;
    /// 源 `Tile::mayPick(data, liquid)`（`LiquidTile.cpp:39-41` 等）。
    fn may_pick(&self, tile_id: i32, data: i32, liquid: bool) -> bool;
    /// 源 `Tile::getAABB(...) == NULL` 判定（无碰撞箱 → solidOnly 跳过）。
    fn tile_has_aabb(&self, tile_id: i32) -> bool;
    /// 源 `Tile::clip` 的形状来源（`updateShape` 后的 xx0..zz1）。
    /// 返回 [xx0, yy0, zz0, xx1, yy1, zz1]。
    fn tile_shape(&self, tile_id: i32, data: i32, x: i32, y: i32, z: i32) -> [f32; 6];
}

/// 源 `Tile::containsX/Y/Z`（`Tile.cpp:704-717`）。
fn contains_x(v: &Vec3, shape: &[f32; 6]) -> bool {
    v.y >= shape[1] && v.y <= shape[4] && v.z >= shape[2] && v.z <= shape[5]
}

fn contains_y(v: &Vec3, shape: &[f32; 6]) -> bool {
    v.x >= shape[0] && v.x <= shape[3] && v.z >= shape[2] && v.z <= shape[5]
}

fn contains_z(v: &Vec3, shape: &[f32; 6]) -> bool {
    v.x >= shape[0] && v.x <= shape[3] && v.y >= shape[1] && v.y <= shape[4]
}

/// 源 `Tile::clip`（`Tile.cpp:398-452`）：tile 局部坐标 6 面 clip + 最近面。
///
/// `shape` = `updateShape` 后的 [xx0, yy0, zz0, xx1, yy1, zz1]。
pub fn tile_clip(
    shape: &[f32; 6],
    xt: i32,
    yt: i32,
    zt: i32,
    a_world: &Vec3,
    b_world: &Vec3,
) -> HitResult {
    // 源 :404-406：坐标平移到 tile 局部
    let sub = Vec3::new(xt as f32, yt as f32, zt as f32);
    let a = Vec3::new(a_world.x - sub.x, a_world.y - sub.y, a_world.z - sub.z);
    let b = Vec3::new(b_world.x - sub.x, b_world.y - sub.y, b_world.z - sub.z);

    let bxh0 = vec3_clip_x(&a, &b, shape[0]);
    let bxh1 = vec3_clip_x(&a, &b, shape[3]);
    let byh0 = vec3_clip_y(&a, &b, shape[1]);
    let byh1 = vec3_clip_y(&a, &b, shape[4]);
    let bzh0 = vec3_clip_z(&a, &b, shape[2]);
    let bzh1 = vec3_clip_z(&a, &b, shape[5]);

    // contains 过滤（源 :420-425）
    let bxh0 = bxh0.filter(|v| contains_x(v, shape));
    let bxh1 = bxh1.filter(|v| contains_x(v, shape));
    let byh0 = byh0.filter(|v| contains_y(v, shape));
    let byh1 = byh1.filter(|v| contains_y(v, shape));
    let bzh0 = bzh0.filter(|v| contains_z(v, shape));
    let bzh1 = bzh1.filter(|v| contains_z(v, shape));

    // 最近面（源 :429-434）：distanceToSqr 最小
    let mut closest: Option<(Vec3, i32)> = None;
    let mut consider = |v: Option<Vec3>, face: i32| {
        if let Some(p) = v {
            let better = match &closest {
                None => true,
                Some((cp, _)) => {
                    a.distance_to_sqr_xyz(p.x, p.y, p.z) < a.distance_to_sqr_xyz(cp.x, cp.y, cp.z)
                }
            };
            if better {
                closest = Some((p, face));
            }
        }
    };
    consider(bxh0, 4);
    consider(bxh1, 5);
    consider(byh0, 0);
    consider(byh1, 1);
    consider(bzh0, 2);
    consider(bzh1, 3);

    match closest {
        None => HitResult::default(),
        Some((p, face)) => {
            // 源 :451：命中点平移回全局坐标
            HitResult::tile(
                xt,
                yt,
                zt,
                face,
                Vec3::new(p.x + sub.x, p.y + sub.y, p.z + sub.z),
            )
        }
    }
}

/// 源 `Level::clip`（`Level.cpp:849-954`）：体素 DDA 遍历。
///
/// `a` 起点（眼位）、`b` 终点；`liquid`/`solid_only` 传给 mayPick 过滤。
#[allow(unused_assignments)]
pub fn level_clip<L: ClipLevel + ?Sized>(
    level: &L,
    a_in: &Vec3,
    b_in: &Vec3,
    liquid: bool,
    solid_only: bool,
) -> HitResult {
    // 源 :854-855：NaN 检查（x != x）
    if a_in.x != a_in.x || a_in.y != a_in.y || a_in.z != a_in.z {
        return HitResult::default();
    }
    if b_in.x != b_in.x || b_in.y != b_in.y || b_in.z != b_in.z {
        return HitResult::default();
    }

    let mut a = Vec3::new(a_in.x, a_in.y, a_in.z);

    let x_tile1 = mc_core::mth::floor(b_in.x);
    let y_tile1 = mc_core::mth::floor(b_in.y);
    let z_tile1 = mc_core::mth::floor(b_in.z);

    let mut x_tile0 = mc_core::mth::floor(a.x);
    let mut y_tile0 = mc_core::mth::floor(a.y);
    let mut z_tile0 = mc_core::mth::floor(a.z);

    let mut max_iterations = 200; // 源 :867
    while max_iterations >= 0 {
        max_iterations -= 1;

        // 源 :869-872
        if a.x != a.x || a.y != a.y || a.z != a.z {
            return HitResult::default();
        }
        if x_tile0 == x_tile1 && y_tile0 == y_tile1 && z_tile0 == z_tile1 {
            return HitResult::default();
        }

        let mut x_clip = 999.0f32;
        let mut y_clip = 999.0f32;
        let mut z_clip = 999.0f32;

        if x_tile1 > x_tile0 {
            x_clip = x_tile0 as f32 + 1.000;
        }
        if x_tile1 < x_tile0 {
            x_clip = x_tile0 as f32 + 0.000;
        }
        if y_tile1 > y_tile0 {
            y_clip = y_tile0 as f32 + 1.000;
        }
        if y_tile1 < y_tile0 {
            y_clip = y_tile0 as f32 + 0.000;
        }
        if z_tile1 > z_tile0 {
            z_clip = z_tile0 as f32 + 1.000;
        }
        if z_tile1 < z_tile0 {
            z_clip = z_tile0 as f32 + 0.000;
        }

        let mut x_dist = 999.0f32;
        let mut y_dist = 999.0f32;
        let mut z_dist = 999.0f32;

        let xd = b_in.x - a.x;
        let yd = b_in.y - a.y;
        let zd = b_in.z - a.z;

        if x_clip != 999.0 {
            x_dist = (x_clip - a.x) / xd;
        }
        if y_clip != 999.0 {
            y_dist = (y_clip - a.y) / yd;
        }
        if z_clip != 999.0 {
            z_dist = (z_clip - a.z) / zd;
        }

        let mut face = 0i32;
        if x_dist < y_dist && x_dist < z_dist {
            face = if x_tile1 > x_tile0 { 4 } else { 5 };
            a.x = x_clip;
            a.y += yd * x_dist;
            a.z += zd * x_dist;
        } else if y_dist < z_dist {
            face = if y_tile1 > y_tile0 { 0 } else { 1 };
            a.x += xd * y_dist;
            a.y = y_clip;
            a.z += zd * y_dist;
        } else {
            face = if z_tile1 > z_tile0 { 2 } else { 3 };
            a.x += xd * z_dist;
            a.y += yd * z_dist;
            a.z = z_clip;
        }

        // 源 :923-938：face 5/1/3 回退 tile 坐标并越过边界
        let mut t_pos = Vec3::new(a.x, a.y, a.z);
        x_tile0 = mc_core::mth::floor(t_pos.x);
        if face == 5 {
            x_tile0 -= 1;
            t_pos.x += 1.0;
        }
        y_tile0 = mc_core::mth::floor(t_pos.y);
        if face == 1 {
            y_tile0 -= 1;
            t_pos.y += 1.0;
        }
        z_tile0 = mc_core::mth::floor(t_pos.z);
        if face == 3 {
            z_tile0 -= 1;
            t_pos.z += 1.0;
        }

        let t = level.get_tile(x_tile0, y_tile0, z_tile0);
        let data = level.get_data(x_tile0, y_tile0, z_tile0);

        // 源 :944-950：solidOnly 要求有 AABB；mayPick 过滤；tile 边界内才返回
        let no_aabb = solid_only && t > 0 && !level.tile_has_aabb(t);
        if !no_aabb && t > 0 && level.may_pick(t, data, liquid) {
            if x_tile0 >= 0 && z_tile0 >= 0 && x_tile0 < 256 && z_tile0 < 256 {
                // 源 :948：tile->clip(...)（默认 AABB 语义）
                let shape = level.tile_shape(t, data, x_tile0, y_tile0, z_tile0);
                let r = tile_clip(&shape, x_tile0, y_tile0, z_tile0, &a, b_in);
                if r.is_hit() {
                    return r;
                }
            }
        }
    }

    HitResult::default()
}
