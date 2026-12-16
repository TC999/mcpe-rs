//! 地形生成：高度场与方块填充（源 `world/level/levelgen/RandomLevelSource.cpp`）。
//!
//! 本模块只含**纯计算**部分：`getHeights`（:514-602）与 `prepareHeights`（:65-136）。
//! 不含 `buildSurfaces`（地表材质）与特征装饰（树/矿/洞），那些另立卡。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-004.md`。

use mc_core::random::Random;

use crate::biome::BiomeKind;
use crate::synth::PerlinNoise;

/// 源 `CHUNK_WIDTH`（`LevelConstants.h:7`）。
pub const CHUNK_WIDTH: i32 = 16;
/// 源 `LEVEL_HEIGHT` / `Level::DEPTH`。
pub const LEVEL_HEIGHT: i32 = 128;
/// 源 `RandomLevelSource::CHUNK_HEIGHT = 8`（`RandomLevelSource.h:37`）。
pub const CHUNK_HEIGHT: i32 = 8;

/// 源 `SNOW_CUTOFF = 0.5f`（`RandomLevelSource.cpp:15`）。
pub const SNOW_CUTOFF: f32 = 0.5;
/// 源 `SNOW_SCALE = 0.3f`（`RandomLevelSource.cpp:16`）。
pub const SNOW_SCALE: f32 = 0.3;

/// 方块 ID（源 `Tile::initTiles`，`Tile.cpp:161-227`）。
pub mod tile_id {
    /// `Tile::rock`（`Tile.cpp:161`）。
    pub const ROCK: u8 = 1;
    /// `Tile::grass`（`Tile.cpp:162`）。
    pub const GRASS: u8 = 2;
    /// `Tile::dirt`（`Tile.cpp:163`）。
    pub const DIRT: u8 = 3;
    /// `Tile::calmWater`（`Tile.cpp:169`）。
    pub const CALM_WATER: u8 = 9;
    /// `Tile::sand`。
    pub const SAND: u8 = 12;
    /// `Tile::ice`（`Tile.cpp:227`）。
    pub const ICE: u8 = 79;
    /// `Tile::unbreakable`（`Tile.cpp:167`，bedrock）。
    pub const UNBREAKABLE: u8 = 7;
    /// `Tile::gravel`（`Tile.cpp:173`）。
    pub const GRAVEL: u8 = 13;
    /// `Tile::sandStone`（`Tile.cpp:183`）。
    pub const SAND_STONE: u8 = 24;
}

/// 地形生成器：持有 8 个 PerlinNoise（源 `RandomLevelSource.h:71-78`）。
///
/// **构造顺序至关重要**：源按成员声明顺序从同一个 `Random` 依次构造，
/// 每层 `ImprovedNoise` 消耗 3 次 `nextFloat` + 256 次 `nextInt`。
pub struct TerrainGenerator {
    pub random: Random,
    lperlin_noise1: PerlinNoise,
    lperlin_noise2: PerlinNoise,
    perlin_noise1: PerlinNoise,
    pub(crate) perlin_noise2: PerlinNoise,
    pub(crate) perlin_noise3: PerlinNoise,
    scale_noise: PerlinNoise,
    depth_noise: PerlinNoise,
    forest_noise: PerlinNoise,
}

impl TerrainGenerator {
    /// 源 `RandomLevelSource::RandomLevelSource`（`RandomLevelSource.cpp:19-42`）。
    ///
    /// 注意：源末尾的 `Random randomCopy = random; randomCopy.nextInt();`
    /// 只推进**副本**，不改变主 `random`（已实测，见 PORT-WORLD-002 勘误），故不移植。
    pub fn new(seed: i64) -> Self {
        let mut random = Random::new(seed);
        // 顺序严格照抄 RandomLevelSource.h:71-78
        let lperlin_noise1 = PerlinNoise::new(&mut random, 16);
        let lperlin_noise2 = PerlinNoise::new(&mut random, 16);
        let perlin_noise1 = PerlinNoise::new(&mut random, 8);
        let perlin_noise2 = PerlinNoise::new(&mut random, 4);
        let perlin_noise3 = PerlinNoise::new(&mut random, 4);
        let scale_noise = PerlinNoise::new(&mut random, 10);
        let depth_noise = PerlinNoise::new(&mut random, 16);
        let forest_noise = PerlinNoise::new(&mut random, 8);

        TerrainGenerator {
            random,
            lperlin_noise1,
            lperlin_noise2,
            perlin_noise1,
            perlin_noise2,
            perlin_noise3,
            scale_noise,
            depth_noise,
            forest_noise,
        }
    }

    /// 源 `getChunk` 里的 `random.setSeed((long)(xOffs*341872712l + zOffs*132899541l))`
    /// （`RandomLevelSource.cpp:496`）。
    ///
    /// `buildSurfaces` 及后续特征装饰都依赖这个状态，必须在生成每个区块前重设。
    pub fn set_random_seed(&mut self, seed: i64) {
        self.random.set_seed(seed);
    }

    /// 源 `forestNoise.getValue(x, z)`（postProcess 的树密度用）。
    pub fn forest_noise_value(&self, x: f32, z: f32) -> f32 {
        self.forest_noise.get_value(x, z)
    }

    /// 各噪声的 `hashCode`（用于对拍时快速定位是哪个噪声错了）。
    pub fn noise_hashes(&self) -> [i32; 8] {
        [
            self.lperlin_noise1.hash_code(),
            self.lperlin_noise2.hash_code(),
            self.perlin_noise1.hash_code(),
            self.perlin_noise2.hash_code(),
            self.perlin_noise3.hash_code(),
            self.scale_noise.hash_code(),
            self.depth_noise.hash_code(),
            self.forest_noise.hash_code(),
        ]
    }

    /// 源 `RandomLevelSource::getHeights`（`RandomLevelSource.cpp:514-602`）。
    ///
    /// 返回 `x_size * y_size * z_size` 个浮点高度值。
    ///
    /// `temperatures` / `downfalls` 必须是 16×16=256 长度的数组
    /// （来自 `BiomeSource::get_biome_block`）。
    #[allow(clippy::too_many_arguments)]
    pub fn get_heights(
        &self,
        x: i32,
        y: i32,
        z: i32,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        temperatures: &[f32],
        downfalls: &[f32],
    ) -> Vec<f32> {
        assert!(
            temperatures.len() >= 256 && downfalls.len() >= 256,
            "temperatures/downfalls 必须是 16x16 数组"
        );

        let s = 684.412f32;
        let hs = 684.412f32;

        let mut sr = vec![0.0f32; x_size * z_size];
        let mut dr = vec![0.0f32; x_size * z_size];
        self.scale_noise
            .get_region_2d_scaled(&mut sr, x, z, x_size, z_size, 1.121, 1.121, 0.5);
        self.depth_noise
            .get_region_2d_scaled(&mut dr, x, z, x_size, z_size, 200.0, 200.0, 0.5);

        let n = x_size * y_size * z_size;
        let mut pnr = vec![0.0f32; n];
        let mut ar = vec![0.0f32; n];
        let mut br = vec![0.0f32; n];
        self.perlin_noise1.get_region(
            &mut pnr,
            x as f32,
            y as f32,
            z as f32,
            x_size,
            y_size,
            z_size,
            s / 80.0,
            hs / 160.0,
            s / 80.0,
        );
        self.lperlin_noise1.get_region(
            &mut ar, x as f32, y as f32, z as f32, x_size, y_size, z_size, s, hs, s,
        );
        self.lperlin_noise2.get_region(
            &mut br, x as f32, y as f32, z as f32, x_size, y_size, z_size, s, hs, s,
        );

        let mut buffer = vec![0.0f32; n];
        let mut p = 0usize;
        let mut pp = 0usize;

        let w_scale = 16 / x_size as i32;
        for xx in 0..x_size {
            let xp = xx as i32 * w_scale + w_scale / 2;
            for zz in 0..z_size {
                let zp = zz as i32 * w_scale + w_scale / 2;
                let temperature = temperatures[(xp * 16 + zp) as usize];
                let downfall = downfalls[(xp * 16 + zp) as usize] * temperature;
                let mut dd = 1.0 - downfall;
                dd *= dd;
                dd *= dd;
                dd = 1.0 - dd;

                let mut scale = (sr[pp] + 256.0) / 512.0;
                scale *= dd;
                if scale > 1.0 {
                    scale = 1.0;
                }

                let mut depth = dr[pp] / 8000.0;
                if depth < 0.0 {
                    depth = -depth * 0.3;
                }
                depth = depth * 3.0 - 2.0;

                if depth < 0.0 {
                    depth /= 2.0;
                    if depth < -1.0 {
                        depth = -1.0;
                    }
                    depth /= 1.4;
                    depth /= 2.0;
                    scale = 0.0;
                } else {
                    if depth > 1.0 {
                        depth = 1.0;
                    }
                    depth /= 8.0;
                }

                if scale < 0.0 {
                    scale = 0.0;
                }
                scale += 0.5;
                depth = depth * y_size as f32 / 16.0;

                let y_center = y_size as f32 / 2.0 + depth * 4.0;

                pp += 1;

                for yy in 0..y_size {
                    // 源 `float val = 0;` 的初值会被下面三个分支全部覆盖，
                    // 但 `val -= y_offs` 依赖它已初始化，故保留声明。
                    #[allow(unused_assignments)]
                    let mut val = 0.0f32;

                    let mut y_offs = (yy as f32 - y_center) * 12.0 / scale;
                    if y_offs < 0.0 {
                        y_offs *= 4.0;
                    }

                    let bb = ar[p] / 512.0;
                    let cc = br[p] / 512.0;

                    let v = (pnr[p] / 10.0 + 1.0) / 2.0;
                    if v < 0.0 {
                        val = bb;
                    } else if v > 1.0 {
                        val = cc;
                    } else {
                        val = bb + (cc - bb) * v;
                    }
                    val -= y_offs;

                    if yy > y_size - 4 {
                        let slide = (yy as f32 - (y_size - 4) as f32) / (4.0 - 1.0);
                        val = val * (1.0 - slide) + -10.0 * slide;
                    }

                    buffer[p] = val;
                    p += 1;
                }
            }
        }

        buffer
    }
}

impl TerrainGenerator {
    /// 源 `RandomLevelSource::prepareHeights`（`RandomLevelSource.cpp:65-136`）。
    ///
    /// 把 `get_heights` 产出的高度场 `buffer` 经三线性插值填成 32768 字节方块数组。
    ///
    /// `temperatures` 必须是 16×16=256 长度的**全区块**温度数组
    /// （注意与 `get_heights` 内部的 `xp*16+zp` 采样索引不同，见任务卡 §3）。
    ///
    /// # Panics
    /// `blocks` 长度不足 32768、`buffer` 长度不足 68、`temperatures` 长度不足 256 时 panic。
    pub fn prepare_heights(&self, blocks: &mut [u8], buffer: &[f32], temperatures: &[f32]) {
        let x_chunks = 16 / CHUNK_WIDTH; // 1
        let water_height = LEVEL_HEIGHT - 64; // 64

        let y_size = 128 / CHUNK_HEIGHT + 1; // 17
        let z_size = x_chunks + 1; // 2

        assert!(
            blocks.len() >= 32768,
            "blocks 长度必须 >= 32768，实际 {}",
            blocks.len()
        );
        assert!(
            buffer.len() >= (((x_chunks + 1) * z_size) * y_size) as usize,
            "buffer 长度不足：{}",
            buffer.len()
        );
        assert!(
            temperatures.len() >= 256,
            "temperatures 长度必须 >= 256，实际 {}",
            temperatures.len()
        );

        for xc in 0..x_chunks {
            for zc in 0..x_chunks {
                for yc in 0..(128 / CHUNK_HEIGHT) {
                    let y_step = 1.0f32 / CHUNK_HEIGHT as f32;

                    let idx = |i: i32, j: i32, k: i32| -> usize {
                        (((xc + i) * z_size + (zc + j)) * y_size + (yc + k)) as usize
                    };

                    let mut s0 = buffer[idx(0, 0, 0)];
                    let mut s1 = buffer[idx(0, 1, 0)];
                    let mut s2 = buffer[idx(1, 0, 0)];
                    let mut s3 = buffer[idx(1, 1, 0)];

                    let s0a = (buffer[idx(0, 0, 1)] - s0) * y_step;
                    let s1a = (buffer[idx(0, 1, 1)] - s1) * y_step;
                    let s2a = (buffer[idx(1, 0, 1)] - s2) * y_step;
                    let s3a = (buffer[idx(1, 1, 1)] - s3) * y_step;

                    for y in 0..CHUNK_HEIGHT {
                        let x_step = 1.0f32 / CHUNK_WIDTH as f32;

                        let mut m_s0 = s0;
                        let mut m_s1 = s1;
                        // 源：_s0a = (s2 - s0) * xStep —— 用 x 方向邻居 s2/s3，不是 s0a/s1a
                        let m_s0a = (s2 - s0) * x_step;
                        let m_s1a = (s3 - s1) * x_step;

                        for x in 0..CHUNK_WIDTH {
                            let mut offs = ((x + xc * CHUNK_WIDTH) << 11)
                                | ((zc * CHUNK_WIDTH) << 7)
                                | (yc * CHUNK_HEIGHT + y);
                            let step = 1 << 7;
                            let z_step = 1.0f32 / CHUNK_WIDTH as f32;

                            let mut val = m_s0;
                            let vala = (m_s1 - m_s0) * z_step;

                            for z in 0..CHUNK_WIDTH {
                                let temp = temperatures[((xc * CHUNK_WIDTH + x) * 16
                                    + (zc * CHUNK_WIDTH + z))
                                    as usize];

                                let mut tile_id: u8 = 0;
                                if yc * CHUNK_HEIGHT + y < water_height {
                                    if temp < SNOW_CUTOFF
                                        && yc * CHUNK_HEIGHT + y >= water_height - 1
                                    {
                                        tile_id = tile_id::ICE;
                                    } else {
                                        tile_id = tile_id::CALM_WATER;
                                    }
                                }
                                if val > 0.0 {
                                    tile_id = tile_id::ROCK;
                                }

                                blocks[offs as usize] = tile_id;
                                offs += step;
                                val += vala;
                            }
                            m_s0 += m_s0a;
                            m_s1 += m_s1a;
                        }

                        s0 += s0a;
                        s1 += s1a;
                        s2 += s2a;
                        s3 += s3a;
                    }
                }
            }
        }
    }
}
/// 源 `RandomLevelSource::buildSurfaces`（`RandomLevelSource.cpp:138-215`）。
impl TerrainGenerator {
    /// 把裸 rock/water 区块按生物群系与噪声替换表层材质。
    ///
    /// `biomes` 长度必须是 256（16×16），按 `x + z*16` 索引。
    ///
    /// # 注意
    /// - 源中 `float temp = 1;` 是**硬编码**（`@todo` 未完成），故 ice 分支永不触发。本实现照抄。
    /// - `offs = (z*16 + x)*128 + y` 与 `prepareHeights` 的 `(x<<11 | z<<7 | y)`
    ///   **x/z 角色互换**，这是源的真实行为（见任务卡 RISK-1）。
    ///
    /// # Panics
    /// `blocks` 长度不足 32768，或 `biomes` 长度不足 256 时 panic。
    pub fn build_surfaces(
        &mut self,
        x_offs: i32,
        z_offs: i32,
        blocks: &mut [u8],
        biomes: &[BiomeKind],
    ) {
        assert!(
            blocks.len() >= 32768,
            "blocks 长度必须 >= 32768，实际 {}",
            blocks.len()
        );
        assert!(
            biomes.len() >= 256,
            "biomes 长度必须 >= 256，实际 {}",
            biomes.len()
        );

        let water_height = LEVEL_HEIGHT - 64; // 64
        let s = 1.0f32 / 32.0;

        let mut sand_buffer = vec![0.0f32; 256];
        let mut gravel_buffer = vec![0.0f32; 256];
        let mut depth_buffer = vec![0.0f32; 256];

        // 源：perlinNoise2.getRegion(sandBuffer, xo*16, zo*16, 0, 16, 16, 1, s, s, 1)
        self.perlin_noise2.get_region(
            &mut sand_buffer,
            (x_offs * 16) as f32,
            (z_offs * 16) as f32,
            0.0,
            16,
            16,
            1,
            s,
            s,
            1.0,
        );
        // 源：perlinNoise2.getRegion(gravelBuffer, xo*16, 109.01340f, zo*16, 16, 1, 16, s, 1, s)
        // 该字面量在 f32 下精度有限（源如此），保留原写法以维持等价。
        #[allow(clippy::excessive_precision)]
        let gravel_y: f32 = 109.01340;
        self.perlin_noise2.get_region(
            &mut gravel_buffer,
            (x_offs * 16) as f32,
            gravel_y,
            (z_offs * 16) as f32,
            16,
            1,
            16,
            s,
            1.0,
            s,
        );
        // 源：perlinNoise3.getRegion(depthBuffer, xo*16, zo*16, 0, 16, 16, 1, s*2, s*2, s*2)
        self.perlin_noise3.get_region(
            &mut depth_buffer,
            (x_offs * 16) as f32,
            (z_offs * 16) as f32,
            0.0,
            16,
            16,
            1,
            s * 2.0,
            s * 2.0,
            s * 2.0,
        );

        for x in 0..16 {
            for z in 0..16 {
                // 源：float temp = 1; // @todo: read temp from BiomeSource
                let temp = 1.0f32;
                let b = crate::biome::biome(biomes[(x + z * 16) as usize]);

                let sand =
                    sand_buffer[(x + z * 16) as usize] + self.random.next_float() * 0.2 > 0.0;
                let gravel =
                    gravel_buffer[(x + z * 16) as usize] + self.random.next_float() * 0.2 > 3.0;
                let run_depth = (depth_buffer[(x + z * 16) as usize] / 3.0
                    + 3.0
                    + self.random.next_float() * 0.25) as i32;

                let mut run: i32 = -1;
                let mut top: u8 = b.top_material;
                let mut material: u8 = b.material;

                for y in (0..=127).rev() {
                    // 源：(z*16 + x)*128 + y —— 注意与 prepareHeights 的 x/z 顺序不同
                    let offs = ((z * 16 + x) * 128 + y) as usize;

                    if y <= self.random.next_int_bounded(5) {
                        blocks[offs] = tile_id::UNBREAKABLE;
                    } else {
                        let old = blocks[offs];

                        if old == 0 {
                            run = -1;
                        } else if old == tile_id::ROCK {
                            if run == -1 {
                                if run_depth <= 0 {
                                    top = 0;
                                    material = tile_id::ROCK;
                                } else if y >= water_height - 4 && y <= water_height + 1 {
                                    top = b.top_material;
                                    material = b.material;

                                    if gravel {
                                        top = 0;
                                        material = tile_id::GRAVEL;
                                    }
                                    if sand {
                                        top = tile_id::SAND;
                                        material = tile_id::SAND;
                                    }
                                }

                                if y < water_height && top == 0 {
                                    if temp < 0.15 {
                                        top = tile_id::ICE;
                                    } else {
                                        top = tile_id::CALM_WATER;
                                    }
                                }

                                run = run_depth;
                                blocks[offs] = if y >= water_height - 1 { top } else { material };
                            } else if run > 0 {
                                run -= 1;
                                blocks[offs] = material;

                                if run == 0 && material == tile_id::SAND {
                                    run = self.random.next_int_bounded(4);
                                    material = tile_id::SAND_STONE;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
