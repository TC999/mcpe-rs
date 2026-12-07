//! 物理几何层（源 `world/phys/`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-016.md`。
//!
//! 本模块只含**纯几何**：不依赖 `Level` / `Entity` / `Tile`，
//! 因此可以直接对拍真实 C++ 源码（L0 逐位）。

pub mod aabb;
pub mod hit_result;
pub mod vec3;

pub use aabb::AABB;
pub use hit_result::{HitResult, HitResultType};
pub use vec3::Vec3;
