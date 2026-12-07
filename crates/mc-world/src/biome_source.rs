//! 温湿度与生物群系查询（源 `world/level/biome/BiomeSource.cpp`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-003.md`。

use mc_core::random::Random;

use crate::biome::{get_biome, BiomeKind};
use crate::synth::PerlinNoise;

/// 源 `BiomeSource::zoom = 2 * 1`（`BiomeSource.cpp:6`）。
const ZOOM: f32 = 2.0;
/// 源 `tempScale = zoom / 80.0f`。
const TEMP_SCALE: f32 = ZOOM / 80.0;
/// 源 `downfallScale = zoom / 40.0f`。
const DOWNFALL_SCALE: f32 = ZOOM / 40.0;
/// 源 `noiseScale = 1 / 4.0f`。
const NOISE_SCALE: f32 = 1.0 / 4.0;

/// 温湿度与生物群系来源。
///
/// 源通过 `Level*` 间接取种子；本实现显式传入（02 §6.4）。
pub struct BiomeSource {
    temperature_map: PerlinNoise,
    downfall_map: PerlinNoise,
    noise_map: PerlinNoise,
}

impl BiomeSource {
    /// 源 `BiomeSource(Level*)`（`BiomeSource.cpp:28-47`）。
    ///
    /// 三个子随机生成器的种子由主种子派生：`seed*9871`、`seed*39811`、`seed*543321`。
    pub fn new(seed: i64) -> Self {
        let mut rnd_temperature = Random::new(seed.wrapping_mul(9871));
        let mut rnd_downfall = Random::new(seed.wrapping_mul(39811));
        let mut rnd_noise = Random::new(seed.wrapping_mul(543321));

        BiomeSource {
            temperature_map: PerlinNoise::new(&mut rnd_temperature, 4),
            downfall_map: PerlinNoise::new(&mut rnd_downfall, 4),
            noise_map: PerlinNoise::new(&mut rnd_noise, 2),
        }
    }

    /// 源 `getBiomeBlock(x, z, w, h)`（`BiomeSource.cpp:84-125`）的结果。
    ///
    /// 返回 `(temperatures, downfalls, biomes)`，长度均为 `w * h`。
    ///
    /// **注意**：源把 `getRegion` 的 `xSize`/`zSize` 都传成 `w`，而循环用 `yy < w, xx < h`。
    /// 实际调用点都是 `w == h == 16`，故无实际影响；此处照抄。
    #[allow(clippy::too_many_arguments)]
    pub fn get_biome_block(
        &self,
        x: i32,
        z: i32,
        w: usize,
        h: usize,
    ) -> (Vec<f32>, Vec<f32>, Vec<BiomeKind>) {
        let size = w * w; // 源：getRegion(..., w, w, ...)
        let mut temperatures = vec![0.0f32; size];
        let mut downfalls = vec![0.0f32; size];
        let mut noises = vec![0.0f32; size];

        self.temperature_map.get_region_2d_scaled(
            &mut temperatures,
            x,
            z,
            w,
            w,
            TEMP_SCALE,
            TEMP_SCALE,
            0.25,
        );
        self.downfall_map.get_region_2d_scaled(
            &mut downfalls,
            x,
            z,
            w,
            w,
            DOWNFALL_SCALE,
            DOWNFALL_SCALE,
            0.3333,
        );
        self.noise_map.get_region_2d_scaled(
            &mut noises,
            x,
            z,
            w,
            w,
            NOISE_SCALE,
            NOISE_SCALE,
            0.588,
        );

        let mut biomes = vec![BiomeKind::Tundra; w * h];
        let mut pp = 0usize;
        for _yy in 0..w {
            for _xx in 0..h {
                let noise = noises[pp] * 1.1 + 0.5;

                let mut split2 = 0.01f32;
                let mut split1 = 1.0 - split2;
                let mut temperature = (temperatures[pp] * 0.15 + 0.7) * split1 + noise * split2;
                split2 = 0.002;
                split1 = 1.0 - split2;
                let mut downfall = (downfalls[pp] * 0.15 + 0.5) * split1 + noise * split2;

                temperature = 1.0 - ((1.0 - temperature) * (1.0 - temperature));
                if temperature < 0.0 {
                    temperature = 0.0;
                }
                if downfall < 0.0 {
                    downfall = 0.0;
                }
                if temperature > 1.0 {
                    temperature = 1.0;
                }
                if downfall > 1.0 {
                    downfall = 1.0;
                }

                temperatures[pp] = temperature;
                downfalls[pp] = downfall;
                biomes[pp] = get_biome(temperature, downfall);
                pp += 1;
            }
        }

        (temperatures, downfalls, biomes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_for_same_seed() {
        let a = BiomeSource::new(12345);
        let b = BiomeSource::new(12345);
        let (ta, da, ba) = a.get_biome_block(0, 0, 16, 16);
        let (tb, db, bb) = b.get_biome_block(0, 0, 16, 16);
        for i in 0..ta.len() {
            assert_eq!(ta[i].to_bits(), tb[i].to_bits());
            assert_eq!(da[i].to_bits(), db[i].to_bits());
            assert_eq!(ba[i], bb[i]);
        }
    }

    #[test]
    fn different_seeds_differ() {
        let a = BiomeSource::new(1);
        let b = BiomeSource::new(2);
        let (ta, _, _) = a.get_biome_block(0, 0, 16, 16);
        let (tb, _, _) = b.get_biome_block(0, 0, 16, 16);
        assert!(
            ta.iter()
                .zip(tb.iter())
                .any(|(x, y)| x.to_bits() != y.to_bits()),
            "不同种子应产生不同温度"
        );
    }

    #[test]
    fn temperature_and_downfall_are_clamped() {
        let s = BiomeSource::new(999);
        for cx in 0..4 {
            for cz in 0..4 {
                let (t, d, _) = s.get_biome_block(cx * 16, cz * 16, 16, 16);
                for v in t {
                    assert!((0.0..=1.0).contains(&v), "温度越界: {v}");
                }
                for v in d {
                    assert!((0.0..=1.0).contains(&v), "湿度越界: {v}");
                }
            }
        }
    }
}
