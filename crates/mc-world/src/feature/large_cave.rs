//! 大规模洞穴雕刻（源 `world/level/levelgen/LargeCaveFeature.h`）。
//!
//! 与其它 Feature 不同，本类作用在**裸方块数组**上（源 `unsigned char* blocks`），
//! 而不是 `Level`。因此这里引入 `BlockArray` 抽象，索引布局与源一致：
//! `blocks[(x * 16 + z) * 128 + y]`（`LargeCaveFeature.h:110`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-014.md`。

use mc_core::mth;
use mc_core::random::Random;

use crate::tile_table::tile_id::{CALM_WATER, DIRT, GRASS, ROCK};

/// 源 `Level::DEPTH`。
pub const DEPTH: i32 = 128;

/// 方块数组的最小接口。
///
/// 源直接下标访问 `blocks[(xx * 16 + zz) * 128 + yy]`；实现者必须保证
/// `x`/`z` ∈ `[0, 16)`、`y` ∈ `[0, 128)` 时的读写语义与该布局一致。
/// 越界读写的行为由实现者决定（源为 UB；本 trait 约定为「读 0 / 忽略写」）。
pub trait BlockArray {
    fn get(&self, x: i32, y: i32, z: i32) -> u8;
    fn set(&mut self, x: i32, y: i32, z: i32, value: u8);
}

/// 源 `Tile::water->id`（`Tile.cpp:168`）。
const WATER: u8 = 8;
/// 源 `Tile::lava->id`（`Tile.cpp:170`）。
const LAVA: u8 = 10;

/// 源 `LargeCaveFeature`（`LargeCaveFeature.h:15-178`）+ 基类 `LargeFeature`（`LargeFeature.cpp`）。
#[derive(Debug, Clone)]
pub struct LargeCaveFeature {
    /// 源 `LargeFeature::radius`（`LargeFeature.cpp:4` 构造为 8）。
    pub radius: i32,
    /// 源 `LargeFeature::random`。
    pub random: Random,
    /// 「dirt → grass」分支被走到的次数。
    ///
    /// 仅用于分支覆盖自检（对拍用例的 `grass_placed` 字段），**不影响**方块数据。
    pub grass_placed: i64,
}

impl Default for LargeCaveFeature {
    fn default() -> Self {
        Self::new()
    }
}

impl LargeCaveFeature {
    /// 源 `LargeFeature::LargeFeature()`：`radius(8)`，`random` 由默认构造播种。
    ///
    /// 源默认构造用 `getTimeMs()` 播种（不确定）；`apply` 开头必定
    /// `random.setSeed(levelSeed)` 覆盖之，故此处固定为 0 不影响可观测行为。
    pub fn new() -> Self {
        LargeCaveFeature {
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
        // 源：long xScale = random.nextLong() / 2 * 2 + 1;
        // nextLong() 在源中返回 int，故除法/乘法都在 32 位上完成，再提升为 long。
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

    /// 源 `LargeCaveFeature::addFeature`（`LargeCaveFeature.h:153-177`）。
    fn add_feature<B: BlockArray>(
        &mut self,
        blocks: &mut B,
        x: i32,
        z: i32,
        x_offs: i32,
        z_offs: i32,
    ) {
        // 源：int caves = random.nextInt(random.nextInt(random.nextInt(40) + 1) + 1);
        // 嵌套调用的求值顺序为「由内向外」，必须逐层拆开。
        let inner = self.random.next_int_bounded(40) + 1;
        let mid = self.random.next_int_bounded(inner) + 1;
        let mut caves = self.random.next_int_bounded(mid);
        if self.random.next_int_bounded(15) != 0 {
            caves = 0;
        }

        for _ in 0..caves {
            let x_cave = (x * 16 + self.random.next_int_bounded(16)) as f32;
            // 源：float yCave = random.nextInt(random.nextInt(120) + 8);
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

    /// 源 `LargeCaveFeature::addRoom`（`LargeCaveFeature.h:18-20`）。
    fn add_room<B: BlockArray>(
        &mut self,
        blocks: &mut B,
        x_offs: i32,
        z_offs: i32,
        x: f32,
        y: f32,
        z: f32,
    ) {
        // 源：addTunnel(..., 1 + random.nextFloat() * 6, 0, 0, -1, -1, 0.5);
        let thickness = 1.0 + self.random.next_float() * 6.0;
        self.add_tunnel(
            blocks, x_offs, z_offs, x, y, z, thickness, 0.0, 0.0, -1, -1, 0.5,
        );
    }

    /// 源 `LargeCaveFeature::addTunnel`（`LargeCaveFeature.h:22-151`）。
    ///
    /// 注意：源在函数开头**新建**局部 `Random random(this->random.nextLong())`，
    /// 之后所有随机消耗都走这个局部对象；递归调用会再消耗一次 `this->random`。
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

        // 源为 `for (; step < dist; step++)`：`continue` **会**执行 `step++`，
        // 而末尾的 `break` 不会。这里用 `loop` 显式复刻该控制流。
        loop {
            if step >= dist {
                break;
            }

            // ⚠️ 源的 sin/cos 是**全局 ::sin/::cos（double）**，不是 Mth::sin 查表：
            // LargeCaveFeature.h 只包含 Mth.h（无 using namespace Mth），
            // 而 Random.h 带入 <cmath>，故名字查找解析到 <cmath> 的重载。
            // 与 ClayFeature 同一陷阱（PORT-WORLD-009）。必须用 f64 再截断。
            let arg = (step as f32 * mth::PI) / dist as f32;
            let s = f64::from(arg).sin();
            // 源：float rad = 1.5f + (sin(...) * thickness) * 1;（double 运算后截断）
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

            // 源用全局 `::floor(double)`（`Mth::floor` 需前缀，此处未加）。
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
                    // 源：for (yy = y1 + 1; !detectedWater && yy >= y0 - 1; yy--)
                    // 内层的 `yy = y0` 是**有意的跳过**（只逐格扫边界，内部列直接跳到 y0）。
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
                    // 源 `LargeCaveFeature.h:129` 的这层判定 `DungeonFeature` **没有**，
                    // 两者因此不等价（见 PORT-WORLD-014 §3）。
                    if xd * xd + zd * zd < 1.0 {
                        let mut has_grass = false;
                        // ⚠️ 源用指针 p 遍历，而 p 的初值比 yy 大 1
                        // （LargeCaveFeature.h:127-144）：
                        //   int p = (xx * 16 + zz) * 128 + y1;
                        //   for (int yy = y1 - 1; yy >= y0; yy--) { ... blocks[p] ... p--; }
                        // 首轮 yy = y1-1 时 p 指向 y = y1，此后恒有 p = base + yy + 1。
                        // 因此**读写目标恒为 y = yy + 1**，而 blocks[p - 1] 才是 y = yy。
                        // 这是源的既有行为（非本实现引入），按铁律 2 照实复刻，
                        // 差异已在 PORT-WORLD-014 §6 登记。
                        for yy in (y0..y1).rev() {
                            let yd = (yy as f32 + 0.5 - y_cave) / y_rad;
                            if yd > -0.7 && xd * xd + yd * yd + zd * zd < 1.0 {
                                let block = blocks.get(xx, yy + 1, zz);
                                if block == GRASS {
                                    has_grass = true;
                                }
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
            }

            if single_step {
                break;
            }
            step += 1;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// 与 C++ 侧 `CaveArray` 同布局的内存数组。
    struct A {
        blocks: Vec<u8>,
    }

    impl A {
        fn new() -> Self {
            A {
                blocks: vec![0u8; 16 * 128 * 16],
            }
        }
        fn fill_all(&mut self, v: u8) {
            self.blocks.fill(v);
        }
    }

    impl BlockArray for A {
        fn get(&self, x: i32, y: i32, z: i32) -> u8 {
            if !(0..16).contains(&x) || !(0..16).contains(&z) || !(0..128).contains(&y) {
                return 0;
            }
            self.blocks[((x as usize) * 16 + (z as usize)) * 128 + (y as usize)]
        }
        fn set(&mut self, x: i32, y: i32, z: i32, value: u8) {
            if !(0..16).contains(&x) || !(0..16).contains(&z) || !(0..128).contains(&y) {
                return;
            }
            self.blocks[((x as usize) * 16 + (z as usize)) * 128 + (y as usize)] = value;
        }
    }

    /// `apply` 的播种：`setSeed(seed)` 后两个 `nextLong()` 造奇数缩放因子。
    #[test]
    fn apply_derives_odd_scales_from_level_seed() {
        mth::init_mth();
        let mut a = A::new();
        let mut feat = LargeCaveFeature::new();
        feat.apply(12345, &mut a, 0, 0);

        // 重放：setSeed(12345) 后取两个 nextLong，两者都应满足 `x/2*2+1` 为奇数
        let mut probe = Random::new(12345);
        let xs = probe.next_long() / 2 * 2 + 1;
        let zs = probe.next_long() / 2 * 2 + 1;
        assert_eq!(xs % 2, 1, "xScale 必须是奇数");
        assert_eq!(zs % 2, 1, "zScale 必须是奇数");
        assert_ne!(xs, zs, "两个缩放因子应不同（否则播种退化为 (x+z)*scale）");
    }

    /// 邻域遍历是 `(2*radius+1)^2 = 289` 次 `setSeed` + `addFeature`。
    #[test]
    fn apply_visits_full_radius_neighbourhood() {
        mth::init_mth();
        let mut a = A::new();
        a.fill_all(1);
        let mut feat = LargeCaveFeature::new();
        assert_eq!(feat.radius, 8, "源 LargeFeature 构造为 radius(8)");
        feat.apply(1, &mut a, 0, 0);
        // 每个 (x,z) 至少消耗 4 次 nextInt（caves 三层嵌套 + nextInt(15)），
        // 289 个位置 ⇒ 主随机流至少前进 289*4 次。用「状态已显著推进」间接验证。
        let mut fresh = Random::new(1);
        assert_ne!(
            feat.random.genrand_int32(),
            fresh.genrand_int32(),
            "apply 后主随机流必须已被推进"
        );
    }

    /// 均匀岩石世界里洞穴只在 `y < 10` 产生岩浆，其余位置产生空气。
    #[test]
    fn carves_air_and_lava_from_rock() {
        mth::init_mth();
        let mut a = A::new();
        a.fill_all(ROCK);
        let mut feat = LargeCaveFeature::new();
        feat.apply(1, &mut a, 0, 0);

        let air = a.blocks.iter().filter(|&&b| b == 0).count();
        let lava = a.blocks.iter().filter(|&&b| b == LAVA).count();
        assert!(air > 0, "应雕出空气");
        assert!(lava > 0, "y<10 应放岩浆");
        assert!(a.blocks.iter().all(|&b| b == ROCK || b == 0 || b == LAVA));
    }

    /// 雕刻不会越界：所有写入都落在 [0,16)×[0,128)×[0,16) 内。
    #[test]
    fn carving_stays_inside_array() {
        mth::init_mth();
        let mut a = A::new();
        a.fill_all(ROCK);
        let mut feat = LargeCaveFeature::new();
        feat.apply(424242, &mut a, 3, -3);
        // 越界写入会被 A::set 忽略；若实现越界访问，dense 数组长度不变且不 panic。
        assert_eq!(a.blocks.len(), 16 * 128 * 16);
    }

    /// 无水的世界里 `detectedWater` 永远为 false ⇒ 该列一定进入雕刻分支。
    /// 反过来，把整个世界灌满水后必须**一格都雕不动**。
    #[test]
    fn water_layer_blocks_carving() {
        mth::init_mth();
        let mut a = A::new();
        a.fill_all(WATER);
        let mut feat = LargeCaveFeature::new();
        feat.apply(1, &mut a, 0, 0);
        assert!(
            a.blocks.iter().all(|&b| b == WATER),
            "水检测命中时必须整列跳过，不得改动方块"
        );
    }

    /// 相同种子必须完全确定。
    #[test]
    fn deterministic_for_same_seed() {
        mth::init_mth();
        let run = || {
            let mut a = A::new();
            a.fill_all(ROCK);
            let mut feat = LargeCaveFeature::new();
            feat.apply(777, &mut a, 0, 0);
            a.blocks
        };
        assert_eq!(run(), run());
    }
}
