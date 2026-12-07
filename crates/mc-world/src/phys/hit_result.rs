//! 命中结果（源 `world/phys/HitResult.h` + `HitResult.cpp`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-016.md` §3.3。

use super::vec3::Vec3;

/// 源 `enum HitResultType`（`HitResult.h:9-13`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitResultType {
    Tile,
    Entity,
    NoHit,
}

/// 源 `HitResult`（`HitResult.h:15-32`）。
///
/// # 差异 D-1
///
/// 源的默认构造（`HitResult.cpp:5-9`）**只**初始化 `type`/`entity`/`indirectHit`，
/// `x`/`y`/`z`/`f`/`pos` 全部是**未初始化内存**（读它们是 UB）。
/// 本实现把它们置 0、`f` 置 -1；在 `NO_HIT` 路径下源也不会读取这些字段。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitResult {
    pub kind: HitResultType,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// 命中面：0=y0 1=y1 2=z0 3=z1 4=x0 5=x1；未命中为 -1。
    pub f: i32,
    pub pos: Vec3,
    /// 源 `indirectHit`：命中脚下所站方块而非实际视线目标。
    pub indirect_hit: bool,
}

impl Default for HitResult {
    /// 源 `HitResult::HitResult()`（`HitResult.cpp:5-9`）。
    fn default() -> Self {
        HitResult {
            kind: HitResultType::NoHit,
            x: 0,
            y: 0,
            z: 0,
            f: -1,
            pos: Vec3::default(),
            indirect_hit: false,
        }
    }
}

impl HitResult {
    /// 源 `HitResult(int, int, int, int, const Vec3&)`（`HitResult.cpp:11-21`）。
    pub fn new_tile(x: i32, y: i32, z: i32, f: i32, pos: Vec3) -> Self {
        HitResult {
            kind: HitResultType::Tile,
            x,
            y,
            z,
            f,
            pos,
            indirect_hit: false,
        }
    }

    /// 源 `HitResult::isHit`（`HitResult.h:25`）。
    pub fn is_hit(&self) -> bool {
        self.kind != HitResultType::NoHit
    }
}
