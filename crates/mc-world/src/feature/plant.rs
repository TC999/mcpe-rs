//! 仙人掌与花（源 `CactusFeature.h` / `FlowerFeature.h`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-009.md`。

use mc_core::random::Random;

use super::BlockWorld;
use crate::tile_table::tile_id::{CACTUS, DIRT, FARMLAND, GRASS, SAND};

/// 源 `CactusTile::canSurvive`（`CactusTile.h:97-104`）。
///
/// 四邻材质不得为 solid；下方须是 cactus 或 sand。
pub fn cactus_can_survive<W: BlockWorld>(world: &W, x: i32, y: i32, z: i32) -> bool {
    if world.get_material(x - 1, y, z).is_solid() {
        return false;
    }
    if world.get_material(x + 1, y, z).is_solid() {
        return false;
    }
    if world.get_material(x, y, z - 1).is_solid() {
        return false;
    }
    if world.get_material(x, y, z + 1).is_solid() {
        return false;
    }
    let below = world.get_tile(x, y - 1, z);
    below == CACTUS || below == SAND
}

/// 源 `Bush::mayPlaceOn`（`Bush.h:69-71`）。
pub fn bush_may_place_on(tile: u8) -> bool {
    tile == GRASS || tile == DIRT || tile == FARMLAND
}

/// 源 `Bush::canSurvive`（`Bush.h:41-43`）。
pub fn bush_can_survive<W: BlockWorld>(world: &W, x: i32, y: i32, z: i32) -> bool {
    (world.get_raw_brightness(x, y, z) >= 8 || world.can_see_sky(x, y, z))
        && bush_may_place_on(world.get_tile(x, y - 1, z))
}

/// 源 `CactusFeature`（`CactusFeature.h:12-33`）。
#[derive(Debug, Clone, Copy, Default)]
pub struct CactusFeature;

impl CactusFeature {
    /// 源 `CactusFeature::place`（`CactusFeature.h:15-32`）。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        for _ in 0..10 {
            // 源：x + nextInt(8) - nextInt(8) —— 两次独立调用
            let x2 = x + random.next_int_bounded(8) - random.next_int_bounded(8);
            let y2 = y + random.next_int_bounded(4) - random.next_int_bounded(4);
            let z2 = z + random.next_int_bounded(8) - random.next_int_bounded(8);

            if world.is_empty_tile(x2, y2, z2) {
                // 源：1 + nextInt(nextInt(3) + 1) —— 内层先算
                let inner = random.next_int_bounded(3) + 1;
                let h = 1 + random.next_int_bounded(inner);

                for yy in 0..h {
                    if cactus_can_survive(world, x2, y2 + yy, z2) {
                        world.set_tile_no_update(x2, y2 + yy, z2, CACTUS);
                    }
                }
            }
        }
        true
    }
}

/// 源 `FlowerFeature`（`FlowerFeature.h:12-33`）。
#[derive(Debug, Clone, Copy)]
pub struct FlowerFeature {
    /// 要放置的方块 ID（flower=37 或 rose=38）。
    pub tile: u8,
}

impl FlowerFeature {
    pub fn new(tile: u8) -> Self {
        FlowerFeature { tile }
    }

    /// 源 `FlowerFeature::place`（`FlowerFeature.h:20-32`）。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        for _ in 0..64 {
            let x2 = x + random.next_int_bounded(8) - random.next_int_bounded(8);
            let y2 = y + random.next_int_bounded(4) - random.next_int_bounded(4);
            let z2 = z + random.next_int_bounded(8) - random.next_int_bounded(8);

            if world.is_empty_tile(x2, y2, z2) && bush_can_survive(world, x2, y2, z2) {
                world.set_tile_no_update(x2, y2, z2, self.tile);
            }
        }
        true
    }
}

/// 源 `ReedTile::mayPlace`（ReedTile.h:41-55）。
pub fn reed_may_place<W: BlockWorld>(world: &W, x: i32, y: i32, z: i32) -> bool {
    use crate::material::materials;
    let id = 83u8; // Tile::reeds
    let below = world.get_tile(x, y - 1, z);
    if below == id {
        return true;
    }
    if below != GRASS && below != DIRT && below != SAND {
        return false;
    }
    if world.get_material(x - 1, y - 1, z) == materials::WATER {
        return true;
    }
    if world.get_material(x + 1, y - 1, z) == materials::WATER {
        return true;
    }
    if world.get_material(x, y - 1, z - 1) == materials::WATER {
        return true;
    }
    if world.get_material(x, y - 1, z + 1) == materials::WATER {
        return true;
    }
    false
}

/// 源 `ReedsFeature`（ReedsFeature.h:12-38）。
#[derive(Debug, Clone, Copy, Default)]
pub struct ReedsFeature;

impl ReedsFeature {
    /// 源 `ReedsFeature::place`（ReedsFeature.h:15-37）。恒返回 true。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        use crate::material::materials;
        for _ in 0..20 {
            let x2 = x + random.next_int_bounded(4) - random.next_int_bounded(4);
            let y2 = y;
            let z2 = z + random.next_int_bounded(4) - random.next_int_bounded(4);
            if world.is_empty_tile(x2, y2, z2) {
                let water_adjacent = world.get_material(x2 - 1, y2 - 1, z2) == materials::WATER
                    || world.get_material(x2 + 1, y2 - 1, z2) == materials::WATER
                    || world.get_material(x2, y2 - 1, z2 - 1) == materials::WATER
                    || world.get_material(x2, y2 - 1, z2 + 1) == materials::WATER;
                if water_adjacent {
                    let inner = random.next_int_bounded(3) + 1;
                    let h = 2 + random.next_int_bounded(inner);
                    for yy in 0..h {
                        if reed_may_place(world, x2, y2 + yy, z2) {
                            world.set_tile_no_update(x2, y2 + yy, z2, 83);
                        }
                    }
                }
            }
        }
        true
    }
}

/// 源 `Bush::canSurvive` 的通用判定（Tallgrass 与 Flower 共用）。
pub fn plant_can_survive<W: BlockWorld>(world: &W, x: i32, y: i32, z: i32) -> bool {
    (world.get_raw_brightness(x, y, z) >= 8 || world.can_see_sky(x, y, z))
        && bush_may_place_on(world.get_tile(x, y - 1, z))
}

/// 源 `TallgrassFeature`（TallgrassFeature.h:8-38）。
#[derive(Debug, Clone, Copy)]
pub struct TallgrassFeature {
    /// 要放置的方块 ID（tallgrass=31）。
    pub tile: u8,
    /// 放置的 data 值（源 `type`）。
    pub kind: i32,
}

impl TallgrassFeature {
    pub fn new(tile: u8, kind: i32) -> Self {
        TallgrassFeature { tile, kind }
    }

    /// 源 `TallgrassFeature::place`（TallgrassFeature.h:17-34）。恒返回 true。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        mut y: i32,
        z: i32,
    ) -> bool {
        // 源：while (((t = getTile) == 0 || t == leaves) && y > 0) y--;
        loop {
            let t = world.get_tile(x, y, z);
            if !((t == 0 || t == 18) && y > 0) {
                break;
            }
            y -= 1;
        }
        for _ in 0..128 {
            let x2 = x + random.next_int_bounded(8) - random.next_int_bounded(8);
            let y2 = y + random.next_int_bounded(4) - random.next_int_bounded(4);
            let z2 = z + random.next_int_bounded(8) - random.next_int_bounded(8);
            if world.is_empty_tile(x2, y2, z2) && plant_can_survive(world, x2, y2, z2) {
                world.set_tile_and_data_no_update(x2, y2, z2, self.tile, self.kind);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::materials;
    use mc_core::mth;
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
                12 | 13 => materials::SAND,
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
    fn cactus_requires_sand_or_cactus_below() {
        let mut w = W::new();
        w.fill(-20, 20, 60, 60, -20, 20, SAND);
        assert!(cactus_can_survive(&w, 0, 61, 0), "沙上可存活");

        let mut w2 = W::new();
        w2.fill(-20, 20, 60, 60, -20, 20, GRASS);
        assert!(!cactus_can_survive(&w2, 0, 61, 0), "草上不可存活");
    }

    #[test]
    fn cactus_rejects_solid_neighbours() {
        let mut w = W::new();
        w.fill(-20, 20, 60, 60, -20, 20, SAND);
        // 放一个石头邻居
        w.blocks.insert((1, 61, 0), 1);
        assert!(!cactus_can_survive(&w, 0, 61, 0), "相邻实心方块应阻止");
    }

    #[test]
    fn bush_may_place_on_three_tiles() {
        assert!(bush_may_place_on(GRASS));
        assert!(bush_may_place_on(DIRT));
        assert!(bush_may_place_on(FARMLAND));
        assert!(!bush_may_place_on(SAND));
        assert!(!bush_may_place_on(0));
    }

    #[test]
    fn flower_places_only_on_valid_ground() {
        mth::init_mth();
        let mut w = W::new();
        w.fill(-20, 20, 60, 60, -20, 20, GRASS);
        let mut r = Random::new(7);
        FlowerFeature::new(37).place(&mut w, &mut r, 0, 61, 0);
        let flowers = w.blocks.values().filter(|&&v| v == 37).count();
        assert!(flowers > 0, "应放置至少一朵花");
    }

    #[test]
    fn cactus_places_column_on_sand() {
        mth::init_mth();
        let mut w = W::new();
        w.fill(-20, 20, 60, 60, -20, 20, SAND);
        let mut r = Random::new(3);
        CactusFeature.place(&mut w, &mut r, 0, 61, 0);
        let cacti = w.blocks.values().filter(|&&v| v == CACTUS).count();
        assert!(cacti > 0, "应放置至少一株仙人掌");
    }
}
