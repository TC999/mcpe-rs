//! 地牢雕刻（源 `world/level/levelgen/DungeonFeature.{h,cpp}`）。
//!
//! # ⚠️ 源中不可达且不可编译
//!
//! 1. 整个文件被 `#if 0 ... #endif` 包裹（`DungeonFeature.h:4-22`、`DungeonFeature.cpp:1-176`）。
//! 2. 全仓库**没有**任何调用点；`RandomLevelSource.cpp:259-264` 里唯一相关的一行是注释，
//!    且写的是不存在的 `MonsterRoomFeature`。
//! 3. 源码本身有语法错误：`DungeonFeature.cpp:130-135` 用 `Tile.dirt.id`（点号）而非
//!    `Tile::dirt->id`，对指针用 `.成员` 是编译错误——这段代码**从未被编译过**。
//! 4. 本版源中**不存在**刷怪笼 / 地牢实体 / `MobSpawnerTile` 的任何实现。
//!
//! 因此本模块按「意图解读 + 完整移植」实现，但**不接入** `RandomLevelSource`，
//! 与源的可达性保持一致（源不生成地牢，本实现也不生成）。
//! 详见 `docs/rewrite/tasks/PORT-WORLD-015.md` §2。
//!
//! # 与 `LargeCaveFeature` 的唯一实质差异
//!
//! `LargeCaveFeature.h:129` 在雕刻前有一层 `if (xd * xd + zd * zd < 1)` 的 xz 门控，
//! `DungeonFeature.cpp:127` **没有**。因此地牢会雕刻 `xd² + zd² >= 1` 的列，
//! 两个 Feature 在相同输入下**必须产生不同结果**（由 `tests/golden_dungeon.rs` 守门）。

use mc_core::mth;
use mc_core::random::Random;

use super::large_cave::{BlockArray, DEPTH};
use crate::tile_table::tile_id::{CALM_WATER, DIRT, GRASS, ROCK};

/// 源 `Tile::water->id`（`Tile.cpp:168`）。
const WATER: u8 = 8;
/// 源 `Tile::lava->id`（`Tile.cpp:170`）。
const LAVA: u8 = 10;

/// 源 `DungeonFeature`（`DungeonFeature.cpp:10-174`）+ 基类 `LargeFeature`。
#[derive(Debug, Clone)]
pub struct DungeonFeature {
    /// 源 `LargeFeature::radius`（`LargeFeature.cpp:4` 构造为 8）。
    pub radius: i32,
    /// 源 `LargeFeature::random`。
    pub random: Random,
    /// 「dirt → grass」分支被走到的次数（仅用于对拍自检，不影响方块数据）。
    pub grass_placed: i64,
}

impl Default for DungeonFeature {
    fn default() -> Self {
        Self::new()
    }
}

impl DungeonFeature {
    /// 源 `LargeFeature::LargeFeature()`：`radius(8)`。
    ///
    /// 源的 `random` 由默认构造用 `getTimeMs()` 播种（不确定）；
    /// `apply` 开头必定 `setSeed(levelSeed)` 覆盖之，故固定为 0 不影响可观测行为。
    pub fn new() -> Self {
        DungeonFeature {
            radius: 8,
            random: Random::new(0),
            grass_placed: 0,
        }
    }

    /// 源 `LargeFeature::apply`（`LargeFeature.cpp:12-26`）。
    pub fn apply<B: BlockArray>(
        &mut self,
        level_seed: i64,
        blocks: &mut B,
        x_offs: i32,
        z_offs: i32,
    ) {
        let r = self.radius;

        self.random.set_seed(level_seed);
        // 源：long xScale = random.nextLong() / 2 * 2 + 1;（32 位运算后提升）
        let x_scale = i64::from(self.random.next_long() / 2 * 2 + 1);
        let z_scale = i64::from(self.random.next_long() / 2 * 2 + 1);

        for x in (x_offs - r)..=(x_offs + r) {
            for z in (z_offs - r)..=(z_offs + r) {
                let seed = (i64::from(x) * x_scale + i64::from(z) * z_scale) ^ level_seed;
                self.random.set_seed(seed);
                self.add_feature(blocks, x, z, x_offs, z_offs);
            }
        }
    }

    /// 源 `DungeonFeature::addFeature`（`DungeonFeature.cpp:147-174`）。
    fn add_feature<B: BlockArray>(
        &mut self,
        blocks: &mut B,
        x: i32,
        z: i32,
        x_offs: i32,
        z_offs: i32,
    ) {
        // 源：int caves = random.nextInt(random.nextInt(random.nextInt(40) + 1) + 1);
        let inner = self.random.next_int_bounded(40) + 1;
        let mid = self.random.next_int_bounded(inner) + 1;
        let mut caves = self.random.next_int_bounded(mid);
        if self.random.next_int_bounded(15) != 0 {
            caves = 0;
        }

        for _ in 0..caves {
            let x_cave = (x * 16 + self.random.next_int_bounded(16)) as f32;
            let y_inner = self.random.next_int_bounded(120) + 8;
            let y_cave = self.random.next_int_bounded(y_inner) as f32;
            let z_cave = (z * 16 + self.random.next_int_bounded(16)) as f32;

            let mut tunnels = 1;
            if self.random.next_int_bounded(4) == 0 {
                self.add_room(blocks, x_offs, z_offs, x_cave, y_cave, z_cave);
                tunnels += self.random.next_int_bounded(4);
            }

            for _ in 0..tunnels {
                let y_rot = self.random.next_float() * mth::PI * 2.0;
                let x_rot = ((self.random.next_float() - 0.5) * 2.0) / 8.0;
                let thickness = self.random.next_float() * 2.0 + self.random.next_float();

                self.add_tunnel(
                    blocks, x_offs, z_offs, x_cave, y_cave, z_cave, thickness, y_rot, x_rot, 0, 0,
                    1.0,
                );
            }
        }
    }

    /// 源 `DungeonFeature::addRoom`（`DungeonFeature.cpp:10-13`）。
    fn add_room<B: BlockArray>(
        &mut self,
        blocks: &mut B,
        x_offs: i32,
        z_offs: i32,
        x: f32,
        y: f32,
        z: f32,
    ) {
        let thickness = 1.0 + self.random.next_float() * 6.0;
        self.add_tunnel(
            blocks, x_offs, z_offs, x, y, z, thickness, 0.0, 0.0, -1, -1, 0.5,
        );
    }

    /// 源 `DungeonFeature::addTunnel`（`DungeonFeature.cpp:15-145`）。
    #[allow(clippy::too_many_arguments)]
    fn add_tunnel<B: BlockArray>(
        &mut self,
        blocks: &mut B,
        x_offs: i32,
        z_offs: i32,
        mut x_cave: f32,
        mut y_cave: f32,
        mut z_cave: f32,
        thickness: f32,
        mut y_rot: f32,
        mut x_rot: f32,
        mut step: i32,
        mut dist: i32,
        y_scale: f32,
    ) {
        let x_mid = (x_offs * 16 + 8) as f32;
        let z_mid = (z_offs * 16 + 8) as f32;

        let mut y_rota = 0.0f32;
        let mut x_rota = 0.0f32;

        // 源在函数开头新建局部 Random（消耗外层一次 nextLong）
        let mut random = Random::new(i64::from(self.random.next_long()));

        if dist <= 0 {
            let max = self.radius * 16 - 16;
            dist = max - random.next_int_bounded(max / 4);
        }
        let mut single_step = false;
        if step == -1 {
            step = dist / 2;
            single_step = true;
        }

        let split_point = random.next_int_bounded(dist / 2) + dist / 4;
        let steep = random.next_int_bounded(6) == 0;

        loop {
            if step >= dist {
                break;
            }

            // 源的 sin/cos 是全局 ::sin/::cos（double），不是 Mth::sin 查表
            // （DungeonFeature.cpp 只包含 Mth.h，无 using namespace Mth）。
            let arg = (step as f32 * mth::PI) / dist as f32;
            let s = f64::from(arg).sin();
            let rad = (1.5f64 + s * f64::from(thickness)) as f32;
            let y_rad = rad * y_scale;

            let xc = f64::from(x_rot).cos() as f32;
            let xs = f64::from(x_rot).sin() as f32;
            x_cave = (f64::from(x_cave) + f64::from(y_rot).cos() * f64::from(xc)) as f32;
            y_cave += xs;
            z_cave = (f64::from(z_cave) + f64::from(y_rot).sin() * f64::from(xc)) as f32;

            if steep {
                x_rot *= 0.92;
            } else {
                x_rot *= 0.7;
            }
            x_rot += x_rota * 0.1;
            y_rot += y_rota * 0.1;

            x_rota *= 0.90;
            y_rota *= 0.75;
            x_rota += (random.next_float() - random.next_float()) * random.next_float() * 2.0;
            y_rota += (random.next_float() - random.next_float()) * random.next_float() * 4.0;

            if !single_step && step == split_point && thickness > 1.0 {
                let t1 = random.next_float() * 0.5 + 0.5;
                self.add_tunnel(
                    blocks,
                    x_offs,
                    z_offs,
                    x_cave,
                    y_cave,
                    z_cave,
                    t1,
                    y_rot - mth::PI / 2.0,
                    x_rot / 3.0,
                    step,
                    dist,
                    1.0,
                );
                let t2 = random.next_float() * 0.5 + 0.5;
                self.add_tunnel(
                    blocks,
                    x_offs,
                    z_offs,
                    x_cave,
                    y_cave,
                    z_cave,
                    t2,
                    y_rot + mth::PI / 2.0,
                    x_rot / 3.0,
                    step,
                    dist,
                    1.0,
                );
                return;
            }
            if !single_step && random.next_int_bounded(4) == 0 {
                step += 1;
                continue;
            }

            {
                let xd = x_cave - x_mid;
                let zd = z_cave - z_mid;
                let remaining = (dist - step) as f32;
                let rr = (thickness + 2.0) + 16.0;
                if xd * xd + zd * zd - (remaining * remaining) > rr * rr {
                    return;
                }
            }

            if x_cave < x_mid - 16.0 - rad * 2.0
                || z_cave < z_mid - 16.0 - rad * 2.0
                || x_cave > x_mid + 16.0 + rad * 2.0
                || z_cave > z_mid + 16.0 + rad * 2.0
            {
                step += 1;
                continue;
            }

            let mut x0 = (f64::from(x_cave - rad)).floor() as i32 - x_offs * 16 - 1;
            let mut x1 = (f64::from(x_cave + rad)).floor() as i32 - x_offs * 16 + 1;
            let mut y0 = (f64::from(y_cave - y_rad)).floor() as i32 - 1;
            let mut y1 = (f64::from(y_cave + y_rad)).floor() as i32 + 1;
            let mut z0 = (f64::from(z_cave - rad)).floor() as i32 - z_offs * 16 - 1;
            let mut z1 = (f64::from(z_cave + rad)).floor() as i32 - z_offs * 16 + 1;

            if x0 < 0 {
                x0 = 0;
            }
            if x1 > 16 {
                x1 = 16;
            }
            if y0 < 1 {
                y0 = 1;
            }
            if y1 > 120 {
                y1 = 120;
            }
            if z0 < 0 {
                z0 = 0;
            }
            if z1 > 16 {
                z1 = 16;
            }

            let mut detected_water = false;
            for xx in x0..x1 {
                if detected_water {
                    break;
                }
                for zz in z0..z1 {
                    if detected_water {
                        break;
                    }
                    let mut yy = y1 + 1;
                    while !detected_water && yy >= y0 - 1 {
                        if !(0..DEPTH).contains(&yy) {
                            yy -= 1;
                            continue;
                        }
                        let b = blocks.get(xx, yy, zz);
                        if b == WATER || b == CALM_WATER {
                            detected_water = true;
                        }
                        if yy != y0 - 1 && xx != x0 && xx != x1 - 1 && zz != z0 && zz != z1 - 1 {
                            yy = y0;
                        }
                        yy -= 1;
                    }
                }
            }
            if detected_water {
                step += 1;
                continue;
            }

            for xx in x0..x1 {
                let xd = ((xx + x_offs * 16) as f32 + 0.5 - x_cave) / rad;
                for zz in z0..z1 {
                    let zd = ((zz + z_offs * 16) as f32 + 0.5 - z_cave) / rad;
                    // ⚠️ 与 LargeCaveFeature 的唯一实质差异：
                    // 源 DungeonFeature.cpp:127 **没有** `if (xd*xd + zd*zd < 1)` 这层门控
                    // （LargeCaveFeature.h:129 有）。因此地牢会雕刻 xz 方向更远的列。
                    let mut has_grass = false;
                    // p 指针错位与 LargeCaveFeature 相同（DungeonFeature.cpp:123-139）：
                    //   int p = (xx * 16 + zz) * 128 + y1;
                    //   for (int yy = y1 - 1; yy >= y0; yy--) { ... blocks[p] ... p--; }
                    for yy in (y0..y1).rev() {
                        let yd = (yy as f32 + 0.5 - y_cave) / y_rad;
                        if yd > -0.7 && xd * xd + yd * yd + zd * zd < 1.0 {
                            let block = blocks.get(xx, yy + 1, zz);
                            if block == GRASS {
                                has_grass = true;
                            }
                            // 源写作 `Tile.dirt.id` / `Tile.grass.id`（点号，编译错误）；
                            // 按意图解读为 `Tile::dirt->id` / `Tile::grass->id`
                            // （PORT-WORLD-015 §6 D-2）。
                            if block == ROCK || block == DIRT || block == GRASS {
                                if yy < 10 {
                                    blocks.set(xx, yy + 1, zz, LAVA);
                                } else {
                                    blocks.set(xx, yy + 1, zz, 0);
                                    if has_grass && blocks.get(xx, yy, zz) == DIRT {
                                        blocks.set(xx, yy, zz, GRASS);
                                        self.grass_placed += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if single_step {
                break;
            }
            step += 1;
        }
    }
}
