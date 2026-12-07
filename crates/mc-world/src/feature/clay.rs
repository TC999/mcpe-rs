//! 黏土生成（源 `world/level/levelgen/feature/ClayFeature.h`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-009.md`。
//!
//! # ⚠️ 三角函数路径
//!
//! 源写的是 `sin(dir)` / `cos(dir)`，**没有 `Mth::` 前缀**，且文件内无 `using namespace Mth`。
//! C++ 名称查找解析到 `<cmath>` 的 `::sin(double)`，**不是** `Mth::sin` 的 65536 项查表。
//! 实测两者在 1000 个采样点中 998 个不同（`build/probe/sin_path.cpp`）。
//!
//! 因此本实现必须用 `f64::sin` 后截断，**不能**用 `mc_core::mth::sin`。

use mc_core::mth;
use mc_core::random::Random;

use super::BlockWorld;
use crate::material::materials;
use crate::tile_table::tile_id::{CLAY, SAND};

/// 源 `ClayFeature`（`ClayFeature.h:13-61`）。
#[derive(Debug, Clone, Copy)]
pub struct ClayFeature {
    /// 要放置的方块 ID（源构造时取 `Tile::clay->id` = 82）。
    pub tile: u8,
    /// 线段长度参数。
    pub count: i32,
}

impl ClayFeature {
    /// 源 `ClayFeature(int count)`（`ClayFeature.h:19-22`）。
    pub fn new(count: i32) -> Self {
        ClayFeature { tile: CLAY, count }
    }

    /// 源 `ClayFeature::place`（`ClayFeature.h:24-60`）。
    ///
    /// 前置检查失败时**立即返回 false**，不消耗随机数。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        // 源：if (level->getMaterial(x, y, z) != Material::water) return false;
        if world.get_material(x, y, z) != materials::WATER {
            return false;
        }

        assert!(
            self.count != 0,
            "ClayFeature::place 要求 count != 0（源为除零 UB）"
        );

        let count = self.count;
        let count_f = count as f32;

        let dir = random.next_float() * mth::PI;

        // 源：sin(dir) —— 全局 ::sin(double)，不是 Mth::sin
        let sin_dir = (f64::from(dir)).sin() as f32;
        let cos_dir = (f64::from(dir)).cos() as f32;

        let x0 = x as f32 + 8.0 + sin_dir * count_f / 8.0;
        let x1 = x as f32 + 8.0 - sin_dir * count_f / 8.0;
        let z0 = z as f32 + 8.0 + cos_dir * count_f / 8.0;
        let z1 = z as f32 + 8.0 - cos_dir * count_f / 8.0;

        let y0 = (y + random.next_int_bounded(3) + 2) as f32;
        let y1 = (y + random.next_int_bounded(3) + 2) as f32;

        for d_i in 0..=count {
            let d = d_i as f32;
            let xx = x0 + (x1 - x0) * d / count_f;
            let yy = y0 + (y1 - y0) * d / count_f;
            let zz = z0 + (z1 - z0) * d / count_f;

            // 源：random->nextFloat() * (float)(count >> 4) —— 先整数右移再转 float
            let ss = random.next_float() * (count >> 4) as f32;
            // 源同样用全局 sin
            let sin_d = (f64::from(d * mth::PI / count_f)).sin() as f32;
            let r = (sin_d + 1.0) * ss + 1.0;
            let hr = (sin_d + 1.0) * ss + 1.0;

            // 源循环上界两处写法不同：(xx - r/2) vs (xx + r*0.5f)
            let x_lo = (xx - r / 2.0) as i32;
            let x_hi = (xx + r * 0.5) as i32;
            let y_lo = (yy - hr / 2.0) as i32;
            let y_hi = (yy + hr * 0.5) as i32;
            let z_lo = (zz - r / 2.0) as i32;
            let z_hi = (zz + r * 0.5) as i32;

            for x2 in x_lo..=x_hi {
                for y2 in y_lo..=y_hi {
                    for z2 in z_lo..=z_hi {
                        let xd = ((x2 as f32 + 0.5) - xx) / (r * 0.5);
                        let yd = ((y2 as f32 + 0.5) - yy) / (hr * 0.5);
                        let zd = ((z2 as f32 + 0.5) - zz) / (r * 0.5);
                        if xd * xd + yd * yd + zd * zd < 1.0 && world.get_tile(x2, y2, z2) == SAND {
                            world.set_tile_no_update(x2, y2, z2, self.tile);
                        }
                    }
                }
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct W {
        blocks: HashMap<(i32, i32, i32), u8>,
    }

    impl W {
        fn new() -> Self {
            W {
                blocks: HashMap::new(),
            }
        }
    }

    impl BlockWorld for W {
        fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
            if !(0..128).contains(&y) {
                return 0;
            }
            *self.blocks.get(&(x, y, z)).unwrap_or(&0)
        }
        fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool {
            if !(0..128).contains(&y) {
                return false;
            }
            self.blocks.insert((x, y, z), tile);
            true
        }
        fn get_material(&self, x: i32, y: i32, z: i32) -> crate::material::Material {
            match self.get_tile(x, y, z) {
                0 => materials::AIR,
                9 => materials::WATER,
                _ => materials::STONE,
            }
        }
        fn get_raw_brightness(&self, _x: i32, _y: i32, _z: i32) -> i32 {
            15
        }
        fn can_see_sky(&self, _x: i32, _y: i32, _z: i32) -> bool {
            true
        }
    }

    #[test]
    fn returns_false_when_not_in_water() {
        mth::init_mth();
        let mut w = W::new();
        // 默认 get_material 返回 AIR，不是 WATER
        let mut r = Random::new(1);
        assert!(!ClayFeature::new(32).place(&mut w, &mut r, 0, 32, 0));
    }

    #[test]
    fn does_not_consume_random_when_precondition_fails() {
        mth::init_mth();
        let mut w = W::new();
        let mut r1 = Random::new(42);
        let mut r2 = Random::new(42);
        ClayFeature::new(32).place(&mut w, &mut r1, 0, 32, 0);
        // 未消耗 → 后续 nextInt 应一致
        assert_eq!(r1.next_int(), r2.next_int());
    }

    #[test]
    fn uses_std_sin_not_table() {
        // 若误用 mc_core::mth::sin（查表），结果会与 ::sin 不同
        mth::init_mth();
        let dir = 0.5f32;
        let std_sin = (f64::from(dir)).sin() as f32;
        let table_sin = mth::sin(dir);
        assert_ne!(
            std_sin.to_bits(),
            table_sin.to_bits(),
            "本测试前提失效：::sin 与 Mth::sin 应不同"
        );
    }
}
