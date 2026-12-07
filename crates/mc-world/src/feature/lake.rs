//! 湖泊生成（源 `world/level/levelgen/feature/LakeFeature.h`）。
//!
//! 在 16×16×8 的体积内用若干个随机椭球堆出 `grid`，再按 grid 把方块替换成
//! 液体（`yy < 4`）或空气（`yy >= 4`）；岩浆湖还会把外壳的实心方块换成岩石，
//! 并在上方暴露的泥土上种草。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-013.md`。
//!
//! # 三角函数
//!
//! 源 `LakeFeature.h` 全文**没有**任何 `sin`/`cos` 调用（与 `ClayFeature` 不同），
//! 因此本文件不需要三角函数，也就没有 `::sin` 与 `Mth::sin` 的路径歧义。

use mc_core::random::Random;

use super::BlockWorld;
use crate::tile_table::tile_id::{DIRT, GRASS, ROCK};

/// grid 的三个维度（源 `LakeFeature.h:31` 的 `16 * 16 * 8`）。
pub const GRID_X: usize = 16;
pub const GRID_Z: usize = 16;
pub const GRID_Y: usize = 8;
const GRID_SIZE: usize = GRID_X * GRID_Z * GRID_Y;

/// 源 `LakeFeature`（`LakeFeature.h:13-125`）。
#[derive(Debug, Clone, Copy)]
pub struct LakeFeature {
    /// 要放置的液体方块 ID（water=8 或 lava=10）。
    pub tile: u8,
}

impl LakeFeature {
    pub fn new(tile: u8) -> Self {
        LakeFeature { tile }
    }

    /// 源 `LakeFeature::place`（`LakeFeature.h:23-124`）。
    ///
    /// 恒返回 `true`（源如此）；中途的边界判定会提前返回 `false`。
    ///
    /// 随机数消耗顺序必须与源一致：
    /// `nextInt(4)`（spots）→ 每个椭球 5 次 `nextFloat` → 岩浆分支的 `nextInt(2)`。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        mut x: i32,
        mut y: i32,
        mut z: i32,
    ) -> bool {
        // 源：x -= 8; z -= 8; while (y > 0 && level->isEmptyTile(x, y, z)) y--; y -= 4;
        x -= 8;
        z -= 8;
        while y > 0 && world.is_empty_tile(x, y, z) {
            y -= 1;
        }
        y -= 4;

        let mut grid = [false; GRID_SIZE];

        // 源：int spots = random->nextInt(4) + 4;
        let spots = random.next_int_bounded(4) + 4;
        for _ in 0..spots {
            // 源：五个连续的 nextFloat（顺序固定，不可合并/重排）
            let xr = random.next_float() * 6.0 + 3.0;
            let yr = random.next_float() * 4.0 + 2.0;
            let zr = random.next_float() * 6.0 + 3.0;

            // 源：nextFloat() * (16 - xr - 2) + 1 + xr / 2 —— 16/2 均为 float 提升
            let xp = random.next_float() * (16.0 - xr - 2.0) + 1.0 + xr / 2.0;
            let yp = random.next_float() * (8.0 - yr - 4.0) + 2.0 + yr / 2.0;
            let zp = random.next_float() * (16.0 - zr - 2.0) + 1.0 + zr / 2.0;

            for xx in 1..15 {
                for zz in 1..15 {
                    for yy in 1..7 {
                        let xd = (xx as f32 - xp) / (xr / 2.0);
                        let yd = (yy as f32 - yp) / (yr / 2.0);
                        let zd = (zz as f32 - zp) / (zr / 2.0);
                        let d = xd * xd + yd * yd + zd * zd;
                        if d < 1.0 {
                            grid[Self::grid_index(xx, zz, yy)] = true;
                        }
                    }
                }
            }
        }

        // 第一轮：外壳材质判定（提前 false 的唯一来源）
        for xx in 0..16 {
            for zz in 0..16 {
                for yy in 0..8 {
                    if Self::is_shell(&grid, xx, zz, yy) {
                        let material = world.get_material(x + xx, y + yy, z + zz);
                        // 源：if (yy >= 4 && m->isLiquid()) return false;
                        if yy >= 4 && material.is_liquid() {
                            return false;
                        }
                        // 源：if (yy < 4 && (!m->isSolid() && getTile != tile)) return false;
                        // 注意短路顺序：先判 !isSolid，为假时不查 getTile
                        if yy < 4
                            && !material.is_solid()
                            && world.get_tile(x + xx, y + yy, z + zz) != self.tile
                        {
                            return false;
                        }
                    }
                }
            }
        }

        // 第二轮：写方块
        for xx in 0..16 {
            for zz in 0..16 {
                for yy in 0..8 {
                    if grid[Self::grid_index(xx, zz, yy)] {
                        let value = if yy >= 4 { 0 } else { self.tile };
                        world.set_tile_no_update(x + xx, y + yy, z + zz, value);
                    }
                }
            }
        }

        // 第三轮：上方暴露的泥土 → 草
        for xx in 0..16 {
            for zz in 0..16 {
                for yy in 4..8 {
                    if grid[Self::grid_index(xx, zz, yy)]
                        && world.get_tile(x + xx, y + yy - 1, z + zz) == DIRT
                        && world.get_sky_brightness(x + xx, y + yy, z + zz) > 0
                    {
                        world.set_tile_no_update(x + xx, y + yy - 1, z + zz, GRASS);
                    }
                }
            }
        }

        // 第四轮：岩浆湖的岩石外壳
        // 源：if (Tile::tiles[tile]->material == Material::lava)
        if self.is_lava() {
            for xx in 0..16 {
                for zz in 0..16 {
                    for yy in 0..8 {
                        if Self::is_shell(&grid, xx, zz, yy) {
                            // 源：(yy<4 || random->nextInt(2)!=0) && getMaterial(...)->isSolid()
                            // 短路：yy < 4 时不消耗随机数
                            let solidify = yy < 4 || random.next_int_bounded(2) != 0;
                            if solidify && world.get_material(x + xx, y + yy, z + zz).is_solid() {
                                world.set_tile_no_update(x + xx, y + yy, z + zz, ROCK);
                            }
                        }
                    }
                }
            }
        }

        true
    }

    /// 源 `grid[((xx) * 16 + (zz)) * 8 + (yy)]`。
    fn grid_index(xx: i32, zz: i32, yy: i32) -> usize {
        ((xx as usize) * GRID_X + (zz as usize)) * GRID_Y + (yy as usize)
    }

    /// 源第一/第四轮共用的 `check` 表达式：非 grid 且六邻中有 grid。
    fn is_shell(grid: &[bool; GRID_SIZE], xx: i32, zz: i32, yy: i32) -> bool {
        if grid[Self::grid_index(xx, zz, yy)] {
            return false;
        }
        (xx < 15 && grid[Self::grid_index(xx + 1, zz, yy)])
            || (xx > 0 && grid[Self::grid_index(xx - 1, zz, yy)])
            || (zz < 15 && grid[Self::grid_index(xx, zz + 1, yy)])
            || (zz > 0 && grid[Self::grid_index(xx, zz - 1, yy)])
            || (yy < 7 && grid[Self::grid_index(xx, zz, yy + 1)])
            || (yy > 0 && grid[Self::grid_index(xx, zz, yy - 1)])
    }

    /// 源 `Tile::tiles[tile]->material == Material::lava`。
    ///
    /// # ⚠️ 为什么按 id 判定而不是比较 `Material`
    ///
    /// 源比较的是**材质单例的指针**；而本工程把 `Material` 建模成值类型
    /// （`PORT-WORLD-007`），`materials::WATER` 与 `materials::LAVA` 的
    /// 五个字段**完全相同**（同为 `MaterialKind::Liquid`、同一组布尔值），
    /// 因此 `WATER == LAVA` 为真，**不能**用来区分液体种类。
    /// 这是值语义与指针语义的差异，已在 PORT-WORLD-013 §6 D-2 登记。
    ///
    /// 对已注册的液体方块，按 id 判定与源按材质判定完全等价：
    /// 水 = 8/9，岩浆 = 10/11（`Tile.cpp:168-171`）。
    fn is_lava(&self) -> bool {
        matches!(self.tile, 10 | 11)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// 最小世界：与源 `Level` 一致的越界语义（y 越界返回 0 / 写入失败）。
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
                0 => crate::material::materials::AIR,
                8 | 9 => crate::material::materials::WATER,
                10 | 11 => crate::material::materials::LAVA,
                _ => crate::material::materials::STONE,
            }
        }
        fn get_raw_brightness(&self, _x: i32, _y: i32, _z: i32) -> i32 {
            0
        }
        fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool {
            ((y + 1)..128).all(|yy| self.get_tile(x, yy, z) == 0)
        }
    }

    /// grid 索引必须是 `(xx*16 + zz)*8 + yy`：源 `LakeFeature.h:53`。
    ///
    /// 三个维度步长分别是 128 / 8 / 1，写反任一维度都会让对拍在非对称场景下失败。
    #[test]
    fn grid_index_is_xz_major_then_y() {
        assert_eq!(LakeFeature::grid_index(1, 0, 0), 128, "xx 步长 = 16*8");
        assert_eq!(LakeFeature::grid_index(0, 1, 0), 8, "zz 步长 = 8");
        assert_eq!(LakeFeature::grid_index(0, 0, 1), 1, "yy 步长 = 1");
        assert_eq!(LakeFeature::grid_index(1, 1, 1), 17 * 8 + 1);
        assert_eq!(LakeFeature::grid_index(15, 15, 7), 2047);
    }

    /// 外壳判定必须是「非 grid 且六邻有 grid」，且**不含自身**。
    #[test]
    fn shell_excludes_self_and_covers_six_neighbours() {
        let mut grid = [false; GRID_SIZE];
        grid[LakeFeature::grid_index(8, 8, 4)] = true;

        assert!(!LakeFeature::is_shell(&grid, 8, 8, 4), "grid 内不算外壳");
        for (dx, dz, dy) in [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            assert!(
                LakeFeature::is_shell(&grid, 8 + dx, 8 + dz, 4 + dy),
                "六邻 {dx},{dz},{dy} 都应是外壳"
            );
        }
        assert!(!LakeFeature::is_shell(&grid, 10, 8, 4), "两格外不是外壳");
    }

    /// 岩浆判定按 id（8/9 水，10/11 岩浆）。
    ///
    /// 源比较的是材质**指针**；本工程的 `Material` 是值类型且 WATER/LAVA 字段相同，
    /// 不能用 `==` 区分（PORT-WORLD-013 §6 D-2）。
    #[test]
    fn lava_is_detected_by_id_not_material_value() {
        assert!(!LakeFeature::new(8).is_lava());
        assert!(!LakeFeature::new(9).is_lava());
        assert!(LakeFeature::new(10).is_lava());
        assert!(LakeFeature::new(11).is_lava());
        // 值语义陷阱的守门断言：WATER 与 LAVA 的 Material 值相等
        assert_eq!(
            crate::material::materials::WATER,
            crate::material::materials::LAVA,
            "若此断言失败，说明 Material 已改为可区分液体种类，D-2 可撤销"
        );
    }

    /// 起点下探：`while (y>0 && isEmptyTile) y--` 后 `y -= 4`。
    #[test]
    fn start_point_descends_through_air_then_minus_four() {
        let mut world = W::new();
        // 地面在 y=59；起点给 y=64（空气）→ 下探到 60 → y_final = 56
        world.fill(-8, 8, 0, 59, -8, 8, ROCK);

        let mut random = Random::new(1);
        LakeFeature::new(8).place(&mut world, &mut random, 0, 64, 0);

        // y_final = 56，湖体覆盖 56..63。
        // 判据 1：y_final - 1 = 55 仍是原始岩石（湖体没有下探到 55 以下）
        assert_eq!(world.get_tile(0, 55, 0), ROCK, "y_final-1 仍为岩石");
        // 判据 2：y_final + 7 = 63 在湖体上半，被写成空气
        assert_eq!(world.get_tile(0, 63, 0), 0, "上半湖体应被清空");
        // 判据 3：地表 y=59 原本是 rock，被湖体覆盖后至少有一格不再是 rock
        assert!(
            (56..=63).any(|y| world.get_tile(0, y, 0) != ROCK),
            "湖体范围内的地表岩石应被改写"
        );
    }

    /// 上半外壳遇到液体立即返回 false，且**不再写任何方块**。
    #[test]
    fn upper_shell_liquid_aborts() {
        let mut world = W::new();
        world.fill(-48, 48, 0, 40, -48, 48, ROCK);
        // 起点层是 rock ⇒ 不下探 ⇒ y_final = 36；上半外壳 y = 40..43
        world.fill(-8, 24, 40, 43, -8, 24, 8);

        let before = world.blocks.clone();
        let mut random = Random::new(7);
        let ret = LakeFeature::new(8).place(&mut world, &mut random, 0, 40, 0);

        assert!(!ret, "上半外壳有液体应返回 false");
        assert_eq!(world.blocks, before, "提前返回时不应写入任何方块");
    }

    /// 下半外壳是空气（非实心且非同类）时立即返回 false。
    #[test]
    fn lower_shell_air_aborts() {
        let mut world = W::new();
        world.fill(-48, 48, 0, 40, -48, 48, ROCK);
        world.fill(-8, 24, 36, 39, -8, 24, 0);

        let mut random = Random::new(8);
        let ret = LakeFeature::new(8).place(&mut world, &mut random, 0, 40, 0);
        assert!(!ret, "下半外壳是空气应返回 false");
    }

    /// 下半外壳是同种液体时**不**中止。
    #[test]
    fn lower_shell_same_liquid_does_not_abort() {
        let mut world = W::new();
        world.fill(-48, 48, 0, 40, -48, 48, ROCK);
        world.fill(-8, 24, 36, 39, -8, 24, 8);

        let mut random = Random::new(9);
        let ret = LakeFeature::new(8).place(&mut world, &mut random, 0, 40, 0);
        assert!(ret, "同类液体不应中止");
    }

    /// 岩浆加固：`yy < 4` 时不消耗随机数（源 `yy < 4 || nextInt(2) != 0` 的短路）。
    ///
    /// 用「岩浆湖」与「水湖」的随机消耗差来反证：水湖完全不走岩浆分支，
    /// 岩浆湖只在上半外壳（yy>=4）消耗 `nextInt(2)`。
    #[test]
    fn lava_solidify_consumes_random_only_for_upper_shell() {
        let build = || {
            let mut w = W::new();
            w.fill(-48, 48, 0, 40, -48, 48, ROCK);
            w
        };

        let mut w1 = build();
        let mut r1 = Random::new(10);
        LakeFeature::new(8).place(&mut w1, &mut r1, 0, 40, 0);
        let water_after = r1.next_int();

        let mut w2 = build();
        let mut r2 = Random::new(10);
        LakeFeature::new(10).place(&mut w2, &mut r2, 0, 40, 0);
        let lava_after = r2.next_int();

        assert_ne!(
            water_after, lava_after,
            "岩浆湖必须比水湖多消耗 nextInt(2)（证明加固分支被走到）"
        );

        // 加固效果必须可观测：把外壳的实心方块换成「非 rock 的实心方块」（dirt），
        // 加固后应出现新的 rock（源写死 `Tile::rock->id`）。
        let dirt_build = || {
            let mut w = W::new();
            w.fill(-48, 48, 0, 40, -48, 48, DIRT);
            w
        };
        let mut w3 = dirt_build();
        let mut r3 = Random::new(10);
        LakeFeature::new(10).place(&mut w3, &mut r3, 0, 40, 0);
        let new_rock = w3.blocks.values().filter(|&&v| v == ROCK).count();
        assert!(new_rock > 0, "岩浆湖应把外壳实心方块加固为 rock");

        // 对照组：水湖在同样布局下不产生任何 rock
        let mut w4 = dirt_build();
        let mut r4 = Random::new(10);
        LakeFeature::new(8).place(&mut w4, &mut r4, 0, 40, 0);
        assert_eq!(
            w4.blocks.values().filter(|&&v| v == ROCK).count(),
            0,
            "水湖不应触发加固"
        );
    }

    /// 种草：`yy >= 4` 的 grid 格下方是 dirt 且可见天空时改为 grass。
    #[test]
    fn grass_replaces_dirt_under_exposed_cells() {
        let mut world = W::new();
        // rock 0..62、dirt 63..64；起点 y=68（空气）→ 下探到 64 → y_final=60
        world.fill(-48, 48, 0, 62, -48, 48, ROCK);
        world.fill(-48, 48, 63, 64, -48, 48, DIRT);

        let mut random = Random::new(5);
        LakeFeature::new(8).place(&mut world, &mut random, 0, 68, 0);

        let grass = world.blocks.values().filter(|&&v| v == GRASS).count();
        assert!(grass > 0, "应至少种一格草");
    }

    /// 水面湖不触发岩浆加固（不额外消耗随机数）。
    #[test]
    fn water_lake_never_solidifies() {
        let mut world = W::new();
        world.fill(-48, 48, 0, 40, -48, 48, ROCK);
        let mut random = Random::new(3);
        LakeFeature::new(8).place(&mut world, &mut random, 0, 40, 0);

        // 只有 spots 与 5*spots 次消耗：1 + 6*spots，可直接重放校验
        let mut probe = Random::new(3);
        let spots = probe.next_int_bounded(4) + 4;
        for _ in 0..(6 * spots) {
            probe.next_float();
        }
        assert_eq!(
            random.next_int(),
            probe.next_int(),
            "水湖的随机消耗应恰为 1 + 6*spots"
        );
    }
}
