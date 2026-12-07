//! 轴对齐包围盒（源 `world/phys/AABB.h`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-016.md` §3.1。
//!
//! # 边界语义（易错）
//!
//! - `intersects`：**相接（共面）算不相交**（`<=` / `>=`）
//! - `intersects_inner`：**相接算相交**（`<` / `>`）
//! - `contains`：**边界点不算在内部**（`<=` / `>=`）

use super::hit_result::HitResult;
use super::vec3::Vec3;

/// 源 `AABB`（`AABB.h:11-247`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AABB {
    pub x0: f32,
    pub y0: f32,
    pub z0: f32,
    pub x1: f32,
    pub y1: f32,
    pub z1: f32,
}

impl Default for AABB {
    /// 源 `AABB()`（`AABB.h:14-18`）：单位立方体。
    fn default() -> Self {
        AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)
    }
}

impl AABB {
    /// 源 `AABB(float, float, float, float, float, float)`（`AABB.h:20-27`）。
    pub fn new(x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) -> Self {
        AABB {
            x0,
            y0,
            z0,
            x1,
            y1,
            z1,
        }
    }

    /// 源 `AABB::set`（`AABB.h:29-37`）。
    pub fn set(&mut self, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) {
        self.x0 = x0;
        self.y0 = y0;
        self.z0 = z0;
        self.x1 = x1;
        self.y1 = y1;
        self.z1 = z1;
    }

    /// 源 `AABB::set(const AABB&)`（`AABB.h:230-237`）。
    pub fn set_from(&mut self, b: &AABB) {
        *self = *b;
    }

    /// 源 `AABB::expand`（`AABB.h:39-57`）。
    ///
    /// 只朝**移动方向**扩张：`xa == 0` 时该轴两个分支都不走。
    pub fn expand(&self, xa: f32, ya: f32, za: f32) -> AABB {
        let mut x0 = self.x0;
        let mut y0 = self.y0;
        let mut z0 = self.z0;
        let mut x1 = self.x1;
        let mut y1 = self.y1;
        let mut z1 = self.z1;

        if xa < 0.0 {
            x0 += xa;
        }
        if xa > 0.0 {
            x1 += xa;
        }

        if ya < 0.0 {
            y0 += ya;
        }
        if ya > 0.0 {
            y1 += ya;
        }

        if za < 0.0 {
            z0 += za;
        }
        if za > 0.0 {
            z1 += za;
        }

        AABB::new(x0, y0, z0, x1, y1, z1)
    }

    /// 源 `AABB::grow`（`AABB.h:59-61`）。
    pub fn grow(&self, xa: f32, ya: f32, za: f32) -> AABB {
        AABB::new(
            self.x0 - xa,
            self.y0 - ya,
            self.z0 - za,
            self.x1 + xa,
            self.y1 + ya,
            self.z1 + za,
        )
    }

    /// 源 `AABB::shrink`（`AABB.h:160-162`）。
    pub fn shrink(&self, xa: f32, ya: f32, za: f32) -> AABB {
        AABB::new(
            self.x0 + xa,
            self.y0 + ya,
            self.z0 + za,
            self.x1 - xa,
            self.y1 - ya,
            self.z1 - za,
        )
    }

    /// 源 `AABB::cloneMove`（`AABB.h:63-65`）。
    pub fn clone_move(&self, xa: f32, ya: f32, za: f32) -> AABB {
        AABB::new(
            self.x0 + xa,
            self.y0 + ya,
            self.z0 + za,
            self.x1 + xa,
            self.y1 + ya,
            self.z1 + za,
        )
    }

    /// 源 `AABB::move`（`AABB.h:129-137`）：就地平移。
    pub fn move_by(&mut self, xa: f32, ya: f32, za: f32) {
        self.x0 += xa;
        self.y0 += ya;
        self.z0 += za;
        self.x1 += xa;
        self.y1 += ya;
        self.z1 += za;
    }

    /// 源 `AABB::copy`（`AABB.h:164-166`）。
    pub fn copy(&self) -> AABB {
        *self
    }

    /// 源 `AABB::clipXCollide`（`AABB.h:67-81`）。
    pub fn clip_x_collide(&self, c: &AABB, xa: f32) -> f32 {
        let mut xa = xa;
        if c.y1 <= self.y0 || c.y0 >= self.y1 {
            return xa;
        }
        if c.z1 <= self.z0 || c.z0 >= self.z1 {
            return xa;
        }

        if xa > 0.0 && c.x1 <= self.x0 {
            let max = self.x0 - c.x1;
            if max < xa {
                xa = max;
            }
        }
        if xa < 0.0 && c.x0 >= self.x1 {
            let max = self.x1 - c.x0;
            if max > xa {
                xa = max;
            }
        }

        xa
    }

    /// 源 `AABB::clipYCollide`（`AABB.h:83-97`）。
    pub fn clip_y_collide(&self, c: &AABB, ya: f32) -> f32 {
        let mut ya = ya;
        if c.x1 <= self.x0 || c.x0 >= self.x1 {
            return ya;
        }
        if c.z1 <= self.z0 || c.z0 >= self.z1 {
            return ya;
        }

        if ya > 0.0 && c.y1 <= self.y0 {
            let max = self.y0 - c.y1;
            if max < ya {
                ya = max;
            }
        }
        if ya < 0.0 && c.y0 >= self.y1 {
            let max = self.y1 - c.y0;
            if max > ya {
                ya = max;
            }
        }

        ya
    }

    /// 源 `AABB::clipZCollide`（`AABB.h:99-113`）。
    pub fn clip_z_collide(&self, c: &AABB, za: f32) -> f32 {
        let mut za = za;
        if c.x1 <= self.x0 || c.x0 >= self.x1 {
            return za;
        }
        if c.y1 <= self.y0 || c.y0 >= self.y1 {
            return za;
        }

        if za > 0.0 && c.z1 <= self.z0 {
            let max = self.z0 - c.z1;
            if max < za {
                za = max;
            }
        }
        if za < 0.0 && c.z0 >= self.z1 {
            let max = self.z1 - c.z0;
            if max > za {
                za = max;
            }
        }

        za
    }

    /// 源 `AABB::intersects(const AABB&)`（`AABB.h:115-120`）：**相接算不相交**。
    pub fn intersects(&self, c: &AABB) -> bool {
        if c.x1 <= self.x0 || c.x0 >= self.x1 {
            return false;
        }
        if c.y1 <= self.y0 || c.y0 >= self.y1 {
            return false;
        }
        if c.z1 <= self.z0 || c.z0 >= self.z1 {
            return false;
        }
        true
    }

    /// 源 `AABB::intersectsInner`（`AABB.h:122-127`）：**相接算相交**。
    pub fn intersects_inner(&self, c: &AABB) -> bool {
        if c.x1 < self.x0 || c.x0 > self.x1 {
            return false;
        }
        if c.y1 < self.y0 || c.y0 > self.y1 {
            return false;
        }
        if c.z1 < self.z0 || c.z0 > self.z1 {
            return false;
        }
        true
    }

    /// 源 `AABB::intersects(6 参)`（`AABB.h:139-144`）：与 `intersects` 同语义。
    pub fn intersects_bounds(
        &self,
        x02: f32,
        y02: f32,
        z02: f32,
        x12: f32,
        y12: f32,
        z12: f32,
    ) -> bool {
        if x12 <= self.x0 || x02 >= self.x1 {
            return false;
        }
        if y12 <= self.y0 || y02 >= self.y1 {
            return false;
        }
        if z12 <= self.z0 || z02 >= self.z1 {
            return false;
        }
        true
    }

    /// 源 `AABB::contains`（`AABB.h:146-151`）：**边界点不算在内部**。
    pub fn contains(&self, p: &Vec3) -> bool {
        if p.x <= self.x0 || p.x >= self.x1 {
            return false;
        }
        if p.y <= self.y0 || p.y >= self.y1 {
            return false;
        }
        if p.z <= self.z0 || p.z >= self.z1 {
            return false;
        }
        true
    }

    /// 源 `AABB::getSize`（`AABB.h:153-158`）。
    pub fn get_size(&self) -> f32 {
        let xs = self.x1 - self.x0;
        let ys = self.y1 - self.y0;
        let zs = self.z1 - self.z0;
        (xs + ys + zs) / 3.0
    }

    /// 源 `AABB::clip`（`AABB.h:168-211`）。
    ///
    /// `face` 的赋值顺序是**后者覆盖前者**（源用指针相等比较），
    /// 多个面等距时最后的 `zh1`（face=3）胜出。必须逐字复刻该顺序。
    pub fn clip(&self, a: &Vec3, b: &Vec3) -> HitResult {
        let mut xh0 = Vec3::default();
        let mut xh1 = Vec3::default();
        let mut yh0 = Vec3::default();
        let mut yh1 = Vec3::default();
        let mut zh0 = Vec3::default();
        let mut zh1 = Vec3::default();

        let mut bxh0 = a.clip_x(b, self.x0, &mut xh0);
        let mut bxh1 = a.clip_x(b, self.x1, &mut xh1);

        let mut byh0 = a.clip_y(b, self.y0, &mut yh0);
        let mut byh1 = a.clip_y(b, self.y1, &mut yh1);

        let mut bzh0 = a.clip_z(b, self.z0, &mut zh0);
        let mut bzh1 = a.clip_z(b, self.z1, &mut zh1);

        if !bxh0 || !self.contains_x(&xh0) {
            bxh0 = false;
        }
        if !bxh1 || !self.contains_x(&xh1) {
            bxh1 = false;
        }
        if !byh0 || !self.contains_y(&yh0) {
            byh0 = false;
        }
        if !byh1 || !self.contains_y(&yh1) {
            byh1 = false;
        }
        if !bzh0 || !self.contains_z(&zh0) {
            bzh0 = false;
        }
        if !bzh1 || !self.contains_z(&zh1) {
            bzh1 = false;
        }

        // 用 Option<usize> 记录「当前最近点」的下标，等价于源的指针比较
        // 0=xh0 1=xh1 2=yh0 3=yh1 4=zh0 5=zh1
        let cands = [
            (bxh0, xh0),
            (bxh1, xh1),
            (byh0, yh0),
            (byh1, yh1),
            (bzh0, zh0),
            (bzh1, zh1),
        ];

        let mut closest: Option<usize> = None;
        for (i, (ok, p)) in cands.iter().enumerate() {
            if !*ok {
                continue;
            }
            match closest {
                None => closest = Some(i),
                Some(c) => {
                    if a.distance_to_sqr(p) < a.distance_to_sqr(&cands[c].1) {
                        closest = Some(i);
                    }
                }
            }
        }

        let Some(idx) = closest else {
            return HitResult::default();
        };

        // 源：face 从 -1 开始，按 xh0, xh1, yh0, yh1, zh0, zh1 的顺序
        // 「若 closest 是它则赋值」，因此**后面的覆盖前面的**。
        let mut face: i32 = -1;
        if idx == 0 {
            face = 4;
        }
        if idx == 1 {
            face = 5;
        }
        if idx == 2 {
            face = 0;
        }
        if idx == 3 {
            face = 1;
        }
        if idx == 4 {
            face = 2;
        }
        if idx == 5 {
            face = 3;
        }

        HitResult::new_tile(0, 0, 0, face, cands[idx].1)
    }

    fn contains_x(&self, v: &Vec3) -> bool {
        v.y >= self.y0 && v.y <= self.y1 && v.z >= self.z0 && v.z <= self.z1
    }

    fn contains_y(&self, v: &Vec3) -> bool {
        v.x >= self.x0 && v.x <= self.x1 && v.z >= self.z0 && v.z <= self.z1
    }

    fn contains_z(&self, v: &Vec3) -> bool {
        v.x >= self.x0 && v.x <= self.x1 && v.y >= self.y0 && v.y <= self.y1
    }
}
