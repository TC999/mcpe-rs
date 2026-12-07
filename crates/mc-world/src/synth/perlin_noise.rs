//! `PerlinNoise`（源 `world/level/levelgen/synth/PerlinNoise.cpp`）。
//!
//! 多倍频叠加：每层 `noise[i](x*pow, y*pow) / pow`，`pow` 逐层减半。
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-002.md`。

use mc_core::random::Random;

use super::improved_noise::{ImprovedNoise, Synth};

/// 多倍频 Perlin 噪声。
#[derive(Debug, Clone)]
pub struct PerlinNoise {
    noise_levels: Vec<ImprovedNoise>,
    levels: i32,
}

impl PerlinNoise {
    /// 源 `PerlinNoise(Random*, int)`（`PerlinNoise.cpp:26-30`）。
    ///
    /// **注意**：每层 `ImprovedNoise` 都从同一个 `random` 消耗随机数，
    /// 因此构造顺序（以及 `levels`）直接决定噪声内容。
    pub fn new(random: &mut Random, levels: i32) -> Self {
        let mut noise_levels = Vec::with_capacity(levels as usize);
        for _ in 0..levels {
            noise_levels.push(ImprovedNoise::new(random));
        }
        PerlinNoise {
            noise_levels,
            levels,
        }
    }

    /// 层数。
    pub fn levels(&self) -> i32 {
        self.levels
    }

    /// 源 `getValue(x, y)`（`PerlinNoise.cpp:32-43`）。
    pub fn get_value(&self, x: f32, y: f32) -> f32 {
        let mut value = 0.0f32;
        let mut pow = 1.0f32;
        for level in &self.noise_levels {
            value += level.get_value_2d(x * pow, y * pow) / pow;
            pow /= 2.0;
        }
        value
    }

    /// 源 `getValue(x, y, z)`（`PerlinNoise.cpp:45-56`）。
    pub fn get_value_3d(&self, x: f32, y: f32, z: f32) -> f32 {
        let mut value = 0.0f32;
        let mut pow = 1.0f32;
        for level in &self.noise_levels {
            value += level.noise(x * pow, y * pow, z * pow) / pow;
            pow /= 2.0;
        }
        value
    }

    /// 源 `getRegion(buffer, x, y, z, xSize, ySize, zSize, xScale, yScale, zScale)`
    /// （`PerlinNoise.cpp:58-75`）。
    ///
    /// `buffer` 长度必须为 `x_size * y_size * z_size`。
    #[allow(clippy::too_many_arguments)]
    pub fn get_region(
        &self,
        buffer: &mut [f32],
        x: f32,
        y: f32,
        z: f32,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_scale: f32,
        y_scale: f32,
        z_scale: f32,
    ) {
        let size = x_size * y_size * z_size;
        assert!(
            buffer.len() >= size,
            "buffer 太短：需要 {size}，实际 {}",
            buffer.len()
        );
        for b in buffer[..size].iter_mut() {
            *b = 0.0;
        }

        let mut pow = 1.0f32;
        for level in &self.noise_levels {
            level.add(
                &mut buffer[..size],
                x,
                y,
                z,
                x_size,
                y_size,
                z_size,
                x_scale * pow,
                y_scale * pow,
                z_scale * pow,
                pow,
            );
            pow /= 2.0;
        }
    }

    /// 源 `getRegion(sr, x, z, xSize, zSize, xScale, zScale, pow)`（`PerlinNoise.cpp:77-80`）。
    ///
    /// 固定 `y = 10.0f, ySize = 1`。
    #[allow(clippy::too_many_arguments)]
    pub fn get_region_2d(
        &self,
        sr: &mut [f32],
        x: i32,
        z: i32,
        x_size: usize,
        z_size: usize,
        x_scale: f32,
        z_scale: f32,
    ) {
        self.get_region(
            sr, x as f32, 10.0, z as f32, x_size, 1, z_size, x_scale, 1.0, z_scale,
        );
    }

    /// 源 `getRegion(sr, x, z, xSize, zSize, xScale, zScale, pow)`（`PerlinNoise.cpp:77-80`）
    /// 的**带 pow 版本**（`BiomeSource.cpp:95-97` 用的正是这个 7 参数重载）。
    ///
    /// 注意：源 `PerlinNoise::getRegion(sr, x, z, xSize, zSize, xScale, zScale, pow)`
    /// 内部**忽略**传入的 `pow`，转调 9 参数版本时固定 `y = 10.0f, ySize = 1`。
    /// 这里的 `_pow` 参数仅为与源签名对齐，**不参与计算**。
    #[allow(clippy::too_many_arguments)]
    pub fn get_region_2d_scaled(
        &self,
        sr: &mut [f32],
        x: i32,
        z: i32,
        x_size: usize,
        z_size: usize,
        x_scale: f32,
        z_scale: f32,
        _pow: f32,
    ) {
        self.get_region_2d(sr, x, z, x_size, z_size, x_scale, z_scale);
    }

    /// 源 `hashCode()`（`PerlinNoise.cpp:82-87`）：i32 溢出回绕。
    pub fn hash_code(&self) -> i32 {
        let mut x: i32 = 4711;
        for level in &self.noise_levels {
            x = x.wrapping_mul(level.hash_code());
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_constructed_from_shared_random() {
        // 两个同种子生成器必须产生完全相同的多倍频结果
        let mut r1 = Random::new(2024);
        let mut r2 = Random::new(2024);
        let n1 = PerlinNoise::new(&mut r1, 4);
        let n2 = PerlinNoise::new(&mut r2, 4);
        assert_eq!(n1.levels(), 4);
        for i in 0..50 {
            let v = i as f32 * 0.37;
            assert_eq!(
                n1.get_value(v, v * 2.0).to_bits(),
                n2.get_value(v, v * 2.0).to_bits()
            );
        }
    }

    #[test]
    fn different_seeds_give_different_noise() {
        let mut r1 = Random::new(1);
        let mut r2 = Random::new(2);
        let n1 = PerlinNoise::new(&mut r1, 4);
        let n2 = PerlinNoise::new(&mut r2, 4);
        let mut any_diff = false;
        for i in 0..50 {
            let v = i as f32 * 0.37;
            if n1.get_value(v, 0.0).to_bits() != n2.get_value(v, 0.0).to_bits() {
                any_diff = true;
                break;
            }
        }
        assert!(any_diff, "不同种子应产生不同噪声");
    }

    #[test]
    fn region_2d_is_not_equivalent_to_per_point_get_value() {
        // 重要发现（C++ 实测 build/probe/grad_probe.cpp）：
        // `getRegion` 走的是 `ImprovedNoise::add()`，其 `ySize==1` 快路径**完全不使用 y**，
        // 而 `getValue(x,y)` 走 `noise(x,y,0)` 会用到 y。两者结果不同，这是源实现的设计。
        // 本测试锁定该差异，防止有人「优化」成一致而破坏对拍。
        let mut r = Random::new(55);
        let n = PerlinNoise::new(&mut r, 3);

        let mut region = vec![0.0f32; 4 * 4];
        n.get_region_2d(&mut region, 0, 0, 4, 4, 1.0, 1.0);

        let mut any_diff = false;
        for z in 0..4usize {
            for x in 0..4usize {
                let per_point = n.get_value(x as f32, 10.0 + z as f32);
                if region[x + z * 4].to_bits() != per_point.to_bits() {
                    any_diff = true;
                }
            }
        }
        assert!(
            any_diff,
            "getRegion 与逐点 getValue 本应不同（add 的 ySize==1 分支忽略 y）；若相同说明实现被误改"
        );
    }

    #[test]
    fn region_2d_is_deterministic() {
        let mut r1 = Random::new(55);
        let mut r2 = Random::new(55);
        let n1 = PerlinNoise::new(&mut r1, 3);
        let n2 = PerlinNoise::new(&mut r2, 3);
        let mut a = vec![0.0f32; 16];
        let mut b = vec![0.0f32; 16];
        n1.get_region_2d(&mut a, 0, 0, 4, 4, 1.0, 1.0);
        n2.get_region_2d(&mut b, 0, 0, 4, 4, 1.0, 1.0);
        for i in 0..16 {
            assert_eq!(a[i].to_bits(), b[i].to_bits(), "index {i}");
        }
    }

    #[test]
    fn hash_code_is_deterministic() {
        let mut r1 = Random::new(8);
        let mut r2 = Random::new(8);
        let n1 = PerlinNoise::new(&mut r1, 5);
        let n2 = PerlinNoise::new(&mut r2, 5);
        assert_eq!(n1.hash_code(), n2.hash_code());
    }
}
