//! 三维向量（源 `world/phys/Vec3.h`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-016.md` §3.2。
//!
//! # ⚠️ 三角函数与开方路径
//!
//! `Vec3.h` 只 `#include <cmath>`，**没有** `using namespace Mth`。因此
//! `sqrt`/`sin`/`cos` 全部解析到 `<cmath>` 的 `double` 重载，
//! 结果再隐式转回 `float`。这与 `Mth::sin` 的 65536 项查表**不同**
//! （见 PORT-WORLD-009 / 014 的同名陷阱）。

/// 源 `Vec3`（`Vec3.h:10-229`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Default for Vec3 {
    fn default() -> Self {
        Vec3::new(0.0, 0.0, 0.0)
    }
}

impl Vec3 {
    /// 源 `Vec3(float, float, float)`（`Vec3.h:19-26`）。
    ///
    /// 源写的是 `if (x == -0.0f) x = 0.0f;`。IEEE-754 下 `+0.0 == -0.0` 为真，
    /// 因此该判断对 **+0 和 -0 都成立**——效果是「所有零都归一化为 +0.0」。
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        // 用 == 而非 is_sign_negative：与源的语义完全一致（+0 也会被改写，但值不变）
        let x = if x == -0.0 { 0.0 } else { x };
        let y = if y == -0.0 { 0.0 } else { y };
        let z = if z == -0.0 { 0.0 } else { z };
        Vec3 { x, y, z }
    }

    /// 源 `Vec3::set`（`Vec3.h:28-33`）：**不做** -0.0 归一化。
    pub fn set(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
    }

    /// 源 `Vec3::normalized`（`Vec3.h:65-69`）。
    pub fn normalized(&self) -> Vec3 {
        // 源：float dist = sqrt(x*x + y*y + z*z);  → 全局 ::sqrt(double) 后截断
        let dist = f64::from(self.x * self.x + self.y * self.y + self.z * self.z).sqrt() as f32;
        if dist < 0.0001 {
            return Vec3::default();
        }
        Vec3::new(self.x / dist, self.y / dist, self.z / dist)
    }

    /// 源 `Vec3::dot`（`Vec3.h:71-73`）。
    pub fn dot(&self, p: &Vec3) -> f32 {
        self.x * p.x + self.y * p.y + self.z * p.z
    }

    /// 源 `Vec3::cross`（`Vec3.h:75-77`）。
    pub fn cross(&self, p: &Vec3) -> Vec3 {
        Vec3::new(
            self.y * p.z - self.z * p.y,
            self.z * p.x - self.x * p.z,
            self.x * p.y - self.y * p.x,
        )
    }

    /// 源 `Vec3::add`（`Vec3.h:79-81`）。
    pub fn add(&self, x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(self.x + x, self.y + y, self.z + z)
    }

    /// 源 `Vec3::addSelf`（`Vec3.h:82-87`）：就地相加，**不走构造器**。
    pub fn add_self(&mut self, x: f32, y: f32, z: f32) {
        self.x += x;
        self.y += y;
        self.z += z;
    }

    /// 源 `Vec3::sub`（`Vec3.h:88-90`）。
    pub fn sub(&self, x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(self.x - x, self.y - y, self.z - z)
    }

    /// 源 `Vec3::subSelf`（`Vec3.h:91-96`）。
    pub fn sub_self(&mut self, x: f32, y: f32, z: f32) {
        self.x -= x;
        self.y -= y;
        self.z -= z;
    }

    /// 源 `Vec3::negate`（`Vec3.h:98-102`）：就地取负，**不走构造器**。
    pub fn negate(&mut self) {
        self.x = -self.x;
        self.y = -self.y;
        self.z = -self.z;
    }

    /// 源 `Vec3::negated`（`Vec3.h:104-106`）。
    pub fn negated(&self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }

    /// 源 `Vec3::distanceTo`（`Vec3.h:108-113`）。
    pub fn distance_to(&self, p: &Vec3) -> f32 {
        let xd = p.x - self.x;
        let yd = p.y - self.y;
        let zd = p.z - self.z;
        f64::from(xd * xd + yd * yd + zd * zd).sqrt() as f32
    }

    /// 源 `Vec3::distanceToSqr`（`Vec3.h:115-120`）。
    pub fn distance_to_sqr(&self, p: &Vec3) -> f32 {
        let xd = p.x - self.x;
        let yd = p.y - self.y;
        let zd = p.z - self.z;
        xd * xd + yd * yd + zd * zd
    }

    /// 源 `Vec3::distanceToSqr(float, float, float)`（`Vec3.h:122-127`）。
    pub fn distance_to_sqr_xyz(&self, x2: f32, y2: f32, z2: f32) -> f32 {
        let xd = x2 - self.x;
        let yd = y2 - self.y;
        let zd = z2 - self.z;
        xd * xd + yd * yd + zd * zd
    }

    /// 源 `Vec3::length`（`Vec3.h:129-131`）。
    pub fn length(&self) -> f32 {
        f64::from(self.x * self.x + self.y * self.y + self.z * self.z).sqrt() as f32
    }

    /// 源 `Vec3::clipX`（`Vec3.h:133-145`）。
    pub fn clip_x(&self, b: &Vec3, xt: f32, result: &mut Vec3) -> bool {
        let xd = b.x - self.x;
        let yd = b.y - self.y;
        let zd = b.z - self.z;

        if xd * xd < 0.000_000_1 {
            return false;
        }
        let d = (xt - self.x) / xd;
        if d < 0.0 || d > 1.0 {
            return false;
        }
        result.set(self.x + xd * d, self.y + yd * d, self.z + zd * d);
        true
    }

    /// 源 `Vec3::clipY`（`Vec3.h:147-159`）。
    pub fn clip_y(&self, b: &Vec3, yt: f32, result: &mut Vec3) -> bool {
        let xd = b.x - self.x;
        let yd = b.y - self.y;
        let zd = b.z - self.z;

        if yd * yd < 0.000_000_1 {
            return false;
        }
        let d = (yt - self.y) / yd;
        if d < 0.0 || d > 1.0 {
            return false;
        }
        result.set(self.x + xd * d, self.y + yd * d, self.z + zd * d);
        true
    }

    /// 源 `Vec3::clipZ`（`Vec3.h:161-173`）。
    pub fn clip_z(&self, b: &Vec3, zt: f32, result: &mut Vec3) -> bool {
        let xd = b.x - self.x;
        let yd = b.y - self.y;
        let zd = b.z - self.z;

        if zd * zd < 0.000_000_1 {
            return false;
        }
        let d = (zt - self.z) / zd;
        if d < 0.0 || d > 1.0 {
            return false;
        }
        result.set(self.x + xd * d, self.y + yd * d, self.z + zd * d);
        true
    }

    /// 源 `Vec3::lerp`（`Vec3.h:181-183`）。
    pub fn lerp(&self, v: &Vec3, a: f32) -> Vec3 {
        Vec3::new(
            self.x + (v.x - self.x) * a,
            self.y + (v.y - self.y) * a,
            self.z + (v.z - self.z) * a,
        )
    }

    /// 源 `Vec3::xRot`（`Vec3.h:185-196`）：绕 x 轴旋转，**就地**。
    pub fn x_rot(&mut self, degs: f32) {
        let cosv = f64::from(degs).cos() as f32;
        let sinv = f64::from(degs).sin() as f32;

        let xx = self.x;
        let yy = self.y * cosv + self.z * sinv;
        let zz = self.z * cosv - self.y * sinv;

        self.x = xx;
        self.y = yy;
        self.z = zz;
    }

    /// 源 `Vec3::yRot`（`Vec3.h:198-209`）。
    pub fn y_rot(&mut self, degs: f32) {
        let cosv = f64::from(degs).cos() as f32;
        let sinv = f64::from(degs).sin() as f32;

        let xx = self.x * cosv + self.z * sinv;
        let yy = self.y;
        let zz = self.z * cosv - self.x * sinv;

        self.x = xx;
        self.y = yy;
        self.z = zz;
    }

    /// 源 `Vec3::zRot`（`Vec3.h:211-222`）。
    pub fn z_rot(&mut self, degs: f32) {
        let cosv = f64::from(degs).cos() as f32;
        let sinv = f64::from(degs).sin() as f32;

        let xx = self.x * cosv + self.y * sinv;
        let yy = self.y * cosv - self.x * sinv;
        let zz = self.z;

        self.x = xx;
        self.y = yy;
        self.z = zz;
    }

    /// 源 `Vec3::fromPolarXY`（`Vec3.h:224-226`）。
    pub fn from_polar_xy(angle: f32, radius: f32) -> Vec3 {
        Vec3::new(
            radius * (f64::from(angle).cos() as f32),
            radius * (f64::from(angle).sin() as f32),
            0.0,
        )
    }
}
