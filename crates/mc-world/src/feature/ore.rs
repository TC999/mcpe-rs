//! 矿脉生成（源 `world/level/levelgen/feature/OreFeature.h`）。
//!
//! 沿一条随机线段做椭球体雕刻，把 `rock` 替换成目标矿物。
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-008.md`。

use mc_core::mth;
use mc_core::random::Random;

use crate::tile_table::tile_id::ROCK;

use super::BlockWorld;

/// 源 `OreFeature`（`OreFeature.h:13-75`）。
#[derive(Debug, Clone, Copy)]
pub struct OreFeature {
    /// 要放置的方块 ID。
    pub tile: u8,
    /// 线段长度参数。
    pub count: i32,
}

impl OreFeature {
    pub fn new(tile: u8, count: i32) -> Self {
        OreFeature { tile, count }
    }

    /// 源 `OreFeature::place`（`OreFeature.h:23-74`）。
    ///
    /// 恒返回 `true`（源如此）。
    ///
    /// # Panics
    /// `count == 0` 时 panic（源为除零 UB；按决策 B）。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        assert!(
            self.count != 0,
            "OreFeature::place 要求 count != 0（源为除零 UB）"
        );

        let count = self.count;
        let count_f = count as f32;

        let dir = random.next_float() * mth::PI;

        let x0 = x as f32 + 8.0 + mth::sin(dir) * count_f / 8.0;
        let x1 = x as f32 + 8.0 - mth::sin(dir) * count_f / 8.0;
        let z0 = z as f32 + 8.0 + mth::cos(dir) * count_f / 8.0;
        let z1 = z as f32 + 8.0 - mth::cos(dir) * count_f / 8.0;

        // 源：(float)(y + random->nextInt(3) + 2) —— 两次独立 nextInt
        let y0 = (y + random.next_int_bounded(3) + 2) as f32;
        let y1 = (y + random.next_int_bounded(3) + 2) as f32;

        for d_i in 0..=count {
            let d = d_i as f32;
            let xx = x0 + (x1 - x0) * d / count_f;
            let yy = y0 + (y1 - y0) * d / count_f;
            let zz = z0 + (z1 - z0) * d / count_f;

            let ss = random.next_float() * count_f / 16.0;
            // 源中 r 与 hr 是**两个独立但相同的表达式**（OreFeature.h:43-44），保留结构
            let r = (mth::sin(d * mth::PI / count_f) + 1.0) * ss + 1.0;
            let hr = (mth::sin(d * mth::PI / count_f) + 1.0) * ss + 1.0;

            let xt0 = (xx - r / 2.0) as i32;
            let yt0 = (yy - hr / 2.0) as i32;
            let zt0 = (zz - r / 2.0) as i32;

            let xt1 = (xx + r / 2.0) as i32;
            let yt1 = (yy + hr / 2.0) as i32;
            let zt1 = (zz + r / 2.0) as i32;

            for x2 in xt0..=xt1 {
                let xd = ((x2 as f32 + 0.5) - xx) / (r / 2.0);
                if xd * xd < 1.0 {
                    for y2 in yt0..=yt1 {
                        let yd = ((y2 as f32 + 0.5) - yy) / (hr / 2.0);
                        if xd * xd + yd * yd < 1.0 {
                            for z2 in zt0..=zt1 {
                                let zd = ((z2 as f32 + 0.5) - zz) / (r / 2.0);
                                if xd * xd + yd * yd + zd * zd < 1.0
                                    && world.get_tile(x2, y2, z2) == ROCK
                                {
                                    world.set_tile_no_update(x2, y2, z2, self.tile);
                                }
                            }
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

    /// 测试用的内存方块世界，边界语义与源 `Level` 一致。
    struct MemWorld {
        blocks: HashMap<(i32, i32, i32), u8>,
    }

    impl MemWorld {
        fn new() -> Self {
            MemWorld {
                blocks: HashMap::new(),
            }
        }
        #[allow(clippy::too_many_arguments)]
        fn fill(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, z0: i32, z1: i32, v: u8) {
            for x in x0..=x1 {
                for y in y0..=y1 {
                    for z in z0..=z1 {
                        self.blocks.insert((x, y, z), v);
                    }
                }
            }
        }
    }

    impl BlockWorld for MemWorld {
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
                0 => crate::material::materials::AIR,
                _ => crate::material::materials::STONE,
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
    fn places_ore_inside_rock_volume() {
        mth::init_mth();
        let mut world = MemWorld::new();
        world.fill(-40, 40, 0, 127, -40, 40, ROCK);

        let mut random = Random::new(12345);
        let feat = OreFeature::new(16, 32); // coal ore
        feat.place(&mut world, &mut random, 0, 32, 0);

        let placed = world.blocks.values().filter(|&&v| v == 16).count();
        assert!(placed > 0, "应至少放置一个方块");
        assert!(placed < 32768, "不应替换全部方块");
    }

    #[test]
    fn does_not_replace_non_rock() {
        mth::init_mth();
        let mut world = MemWorld::new();
        // 全是 dirt(3)，不应被替换
        world.fill(-40, 40, 0, 127, -40, 40, 3);

        let mut random = Random::new(999);
        let feat = OreFeature::new(16, 32);
        feat.place(&mut world, &mut random, 0, 32, 0);

        assert!(world.blocks.values().all(|&v| v == 3), "非 rock 不应被替换");
    }

    #[test]
    fn deterministic_for_same_seed() {
        mth::init_mth();
        let run = || {
            let mut world = MemWorld::new();
            world.fill(-40, 40, 0, 127, -40, 40, ROCK);
            let mut random = Random::new(777);
            OreFeature::new(15, 16).place(&mut world, &mut random, 0, 32, 0);
            let mut v: Vec<((i32, i32, i32), u8)> = world.blocks.into_iter().collect();
            v.sort();
            v
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn out_of_bounds_y_is_ignored() {
        mth::init_mth();
        let mut world = MemWorld::new();
        // 只填 y=0..127，但让特征中心在 y=0，椭球会下探到负 y
        world.fill(-40, 40, 0, 127, -40, 40, ROCK);
        let mut random = Random::new(1);
        OreFeature::new(16, 32).place(&mut world, &mut random, 0, 0, 0);
        // 不应 panic，且负 y 不产生条目
        assert!(world.blocks.keys().all(|&(_, y, _)| (0..128).contains(&y)));
    }

    #[test]
    #[should_panic(expected = "count != 0")]
    fn zero_count_panics() {
        mth::init_mth();
        let mut world = MemWorld::new();
        let mut random = Random::new(1);
        OreFeature::new(16, 0).place(&mut world, &mut random, 0, 32, 0);
    }
}
