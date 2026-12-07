//! 涌泉（源 `world/level/levelgen/feature/SpringFeature.h`）。
//!
//! 在岩石包围的洞穴中生成水/岩浆源。判定是**纯几何**的：
//! 上下为 rock、自身为空或 rock、四邻恰好 3 个 rock 且 1 个空。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-012.md`。

use mc_core::random::Random;

use super::BlockWorld;
use crate::tile_table::tile_id::ROCK;

/// 源 `SpringFeature`（`SpringFeature.h:12-48`）。
#[derive(Debug, Clone, Copy)]
pub struct SpringFeature {
    /// 要放置的液体方块 ID（water=8 或 lava=10）。
    pub tile: u8,
}

impl SpringFeature {
    pub fn new(tile: u8) -> Self {
        SpringFeature { tile }
    }

    /// 源 `SpringFeature::place`（`SpringFeature.h:21-47`）。
    ///
    /// **恒返回 `true`**，即使没有生成涌泉（源如此）。
    ///
    /// **不消耗任何随机数**：源把 `random` 只传给 `tick`，
    /// 而 `LiquidTile::tick` 转调 `Tile::tick` 的空实现。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        _random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        if world.get_tile(x, y + 1, z) != ROCK {
            return false;
        }
        if world.get_tile(x, y - 1, z) != ROCK {
            return false;
        }

        let self_tile = world.get_tile(x, y, z);
        if self_tile != 0 && self_tile != ROCK {
            return false;
        }

        let mut rock_count = 0;
        if world.get_tile(x - 1, y, z) == ROCK {
            rock_count += 1;
        }
        if world.get_tile(x + 1, y, z) == ROCK {
            rock_count += 1;
        }
        if world.get_tile(x, y, z - 1) == ROCK {
            rock_count += 1;
        }
        if world.get_tile(x, y, z + 1) == ROCK {
            rock_count += 1;
        }

        let mut hole_count = 0;
        if world.is_empty_tile(x - 1, y, z) {
            hole_count += 1;
        }
        if world.is_empty_tile(x + 1, y, z) {
            hole_count += 1;
        }
        if world.is_empty_tile(x, y, z - 1) {
            hole_count += 1;
        }
        if world.is_empty_tile(x, y, z + 1) {
            hole_count += 1;
        }

        if rock_count == 3 && hole_count == 1 {
            // 源用 setTile（会通知监听器）；无监听器的世界中与 setTileNoUpdate 等价
            world.set_tile_no_update(x, y, z, self.tile);
            // 源的 instaTick + Tile::tick 无副作用（LiquidTile::tick 转调空基类），不移植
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
        fn set(&mut self, x: i32, y: i32, z: i32, v: u8) {
            self.blocks.insert((x, y, z), v);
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
        fn get_material(&self, _x: i32, _y: i32, _z: i32) -> crate::material::Material {
            crate::material::materials::STONE
        }
        fn get_raw_brightness(&self, _x: i32, _y: i32, _z: i32) -> i32 {
            0
        }
        fn can_see_sky(&self, _x: i32, _y: i32, _z: i32) -> bool {
            false
        }
    }

    #[test]
    fn requires_rock_above_and_below() {
        let mut w = W::new();
        w.set(0, 10, 0, 0);
        let mut r = Random::new(1);
        // 上下都不是 rock
        assert!(!SpringFeature::new(8).place(&mut w, &mut r, 0, 10, 0));

        let mut w2 = W::new();
        w2.set(0, 11, 0, ROCK);
        w2.set(0, 9, 0, ROCK);
        w2.set(0, 10, 0, 0);
        // 四邻全空 → rockCount=0，不生成但返回 true
        assert!(SpringFeature::new(8).place(&mut w2, &mut r, 0, 10, 0));
    }

    #[test]
    fn places_when_three_rock_and_one_hole() {
        let mut w = W::new();
        w.set(0, 11, 0, ROCK);
        w.set(0, 9, 0, ROCK);
        w.set(0, 10, 0, 0);
        // 四邻：3 个 rock + 1 个空
        w.set(-1, 10, 0, ROCK);
        w.set(1, 10, 0, ROCK);
        w.set(0, 10, -1, ROCK);
        // (0,10,1) 保持空

        let mut r = Random::new(1);
        assert!(SpringFeature::new(8).place(&mut w, &mut r, 0, 10, 0));
        assert_eq!(w.get_tile(0, 10, 0), 8, "应放置水");
    }

    #[test]
    fn does_not_place_with_two_holes() {
        let mut w = W::new();
        w.set(0, 11, 0, ROCK);
        w.set(0, 9, 0, ROCK);
        w.set(0, 10, 0, 0);
        w.set(-1, 10, 0, ROCK);
        w.set(1, 10, 0, ROCK);
        // 两个空邻
        let mut r = Random::new(1);
        assert!(SpringFeature::new(8).place(&mut w, &mut r, 0, 10, 0));
        assert_eq!(w.get_tile(0, 10, 0), 0, "不应放置");
    }

    #[test]
    fn does_not_consume_random() {
        let mut w = W::new();
        w.set(0, 11, 0, ROCK);
        w.set(0, 9, 0, ROCK);
        w.set(-1, 10, 0, ROCK);
        w.set(1, 10, 0, ROCK);
        w.set(0, 10, -1, ROCK);

        let mut r1 = Random::new(42);
        let mut r2 = Random::new(42);
        SpringFeature::new(8).place(&mut w, &mut r1, 0, 10, 0);
        assert_eq!(r1.next_int(), r2.next_int(), "place 不应消耗随机数");
    }

    #[test]
    fn rejects_non_rock_non_air_self() {
        let mut w = W::new();
        w.set(0, 11, 0, ROCK);
        w.set(0, 9, 0, ROCK);
        w.set(0, 10, 0, 2); // grass
        let mut r = Random::new(1);
        assert!(!SpringFeature::new(8).place(&mut w, &mut r, 0, 10, 0));
    }
}
