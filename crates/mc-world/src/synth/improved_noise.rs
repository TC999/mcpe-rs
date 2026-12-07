//! `ImprovedNoise`（源 `world/level/levelgen/synth/ImprovedNoise.cpp`）。
//!
//! 经典 Perlin 噪声。**每个浮点运算顺序都与源一致**，不做代数化简（03 §7）。
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-002.md`。

use mc_core::random::Random;

/// 2D/3D 噪声（源 `Synth` 抽象基类）。
pub trait Synth {
    /// 源 `Synth::getValue(float x, float y)`。
    fn get_value_2d(&self, x: f32, y: f32) -> f32;

    /// 源 `Synth::create(width, height, result)`（`Synth.cpp:13-20`）。
    fn create(&self, width: usize, height: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; width * height];
        for y in 0..height {
            for x in 0..width {
                out[x + y * width] = self.get_value_2d(x as f32, y as f32);
            }
        }
        out
    }
}

/// 单个八度的 Perlin 噪声。
#[derive(Debug, Clone)]
pub struct ImprovedNoise {
    /// 512 项置换表（源 `int p[512]`）。
    p: [i32; 512],
    pub scale: f32,
    pub xo: f32,
    pub yo: f32,
    pub zo: f32,
}

impl Default for ImprovedNoise {
    /// 源 `ImprovedNoise()`（`ImprovedNoise.cpp:4-8`）：内部 `Random random(1)`。
    fn default() -> Self {
        let mut random = Random::new(1);
        Self::new(&mut random)
    }
}

impl ImprovedNoise {
    /// 源 `ImprovedNoise(Random*)`（`ImprovedNoise.cpp:10-13`）。
    pub fn new(random: &mut Random) -> Self {
        let mut noise = ImprovedNoise {
            p: [0; 512],
            scale: 0.0,
            xo: 0.0,
            yo: 0.0,
            zo: 0.0,
        };
        noise.init(random);
        noise
    }

    /// 源 `init(Random*)`（`ImprovedNoise.cpp:15-32`）。
    ///
    /// 注意：`nextInt(256 - i)` 的参数随 `i` 递减，与标准 Perlin 实现不同。
    pub fn init(&mut self, random: &mut Random) {
        self.xo = random.next_float() * 256.0;
        self.yo = random.next_float() * 256.0;
        self.zo = random.next_float() * 256.0;

        for i in 0..256 {
            self.p[i] = i as i32;
        }

        for i in 0..256 {
            let j = random.next_int_bounded(256 - i as i32) + i as i32;
            self.p.swap(i, j as usize);
            self.p[i + 256] = self.p[i];
        }
    }

    /// 源 `noise(_x, _y, _z)`（`ImprovedNoise.cpp:34-70`）。
    pub fn noise(&self, _x: f32, _y: f32, _z: f32) -> f32 {
        let mut x = _x + self.xo;
        let mut y = _y + self.yo;
        let mut z = _z + self.zo;

        // 源：int xf = (int)x; if (x < xf) xf--;  —— 向负无穷取整
        let mut xf = x as i32;
        if x < xf as f32 {
            xf -= 1;
        }
        let mut yf = y as i32;
        if y < yf as f32 {
            yf -= 1;
        }
        let mut zf = z as i32;
        if z < zf as f32 {
            zf -= 1;
        }

        let x_idx = (xf & 255) as usize;
        let y_idx = (yf & 255) as usize;
        let z_idx = (zf & 255) as usize;

        x -= xf as f32;
        y -= yf as f32;
        z -= zf as f32;

        let u = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
        let v = y * y * y * (y * (y * 6.0 - 15.0) + 10.0);
        let w = z * z * z * (z * (z * 6.0 - 15.0) + 10.0);

        let a = self.p[x_idx] + y_idx as i32;
        let aa = self.p[a as usize] + z_idx as i32;
        let ab = self.p[a as usize + 1] + z_idx as i32;
        let b = self.p[x_idx + 1] + y_idx as i32;
        let ba = self.p[b as usize] + z_idx as i32;
        let bb = self.p[b as usize + 1] + z_idx as i32;

        lerp(
            w,
            lerp(
                v,
                lerp(
                    u,
                    Self::grad(self.p[aa as usize], x, y, z),
                    Self::grad(self.p[ba as usize], x - 1.0, y, z),
                ),
                lerp(
                    u,
                    Self::grad(self.p[ab as usize], x, y - 1.0, z),
                    Self::grad(self.p[bb as usize], x - 1.0, y - 1.0, z),
                ),
            ),
            lerp(
                v,
                lerp(
                    u,
                    Self::grad(self.p[aa as usize + 1], x, y, z - 1.0),
                    Self::grad(self.p[ba as usize + 1], x - 1.0, y, z - 1.0),
                ),
                lerp(
                    u,
                    Self::grad(self.p[ab as usize + 1], x, y - 1.0, z - 1.0),
                    Self::grad(self.p[bb as usize + 1], x - 1.0, y - 1.0, z - 1.0),
                ),
            ),
        )
    }

    /// 源 `grad(hash, x, y, z)`（`ImprovedNoise.cpp:87-95`）。
    #[inline]
    pub fn grad(hash: i32, x: f32, y: f32, z: f32) -> f32 {
        let h = hash & 15;
        let u = if h < 8 { x } else { y };
        let v = if h < 4 {
            y
        } else if h == 12 || h == 14 {
            x
        } else {
            z
        };
        (if (h & 1) == 0 { u } else { -u }) + (if (h & 2) == 0 { v } else { -v })
    }

    /// 源 `grad2(hash, x, z)`（`ImprovedNoise.cpp:77-85`）。
    ///
    /// **注意**：`u` 的公式与 `grad` 不同 —— `(1-((h&8)>>3))*x`。
    #[inline]
    pub fn grad2(hash: i32, x: f32, z: f32) -> f32 {
        let h = hash & 15;
        let u = (1 - ((h & 8) >> 3)) as f32 * x;
        let v = if h < 4 {
            0.0
        } else if h == 12 || h == 14 {
            x
        } else {
            z
        };
        (if (h & 1) == 0 { u } else { -u }) + (if (h & 2) == 0 { v } else { -v })
    }

    /// 源 `hashCode()`（`ImprovedNoise.cpp:199-204`）：i32 溢出回绕。
    pub fn hash_code(&self) -> i32 {
        let mut x: i32 = 4711;
        for i in 0..512 {
            x = x.wrapping_mul(37).wrapping_add(self.p[i]);
        }
        x
    }
}

impl Synth for ImprovedNoise {
    /// 源 `getValue(x, y)`（`ImprovedNoise.cpp:97-100`）：等价于 `noise(x, y, 0)`。
    fn get_value_2d(&self, x: f32, y: f32) -> f32 {
        self.noise(x, y, 0.0)
    }
}

/// 源 `lerp(t, a, b)`（`ImprovedNoise.cpp:72-75`）。
#[inline]
pub fn lerp(t: f32, a: f32, b: f32) -> f32 {
    a + t * (b - a)
}

impl ImprovedNoise {
    /// 源 `add(buffer, _x, _y, _z, xSize, ySize, zSize, xs, ys, zs, pow)`
    /// （`ImprovedNoise.cpp:107-197`）。
    ///
    /// 两个分支：`y_size == 1` 的快路径，与通用路径（含 `y_old` 缓存）。
    ///
    /// 必须逐行对照源实现：`A/AA/AB/B/BA/BB` 是跨迭代的可变状态。
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &self,
        buffer: &mut [f32],
        _x: f32,
        _y: f32,
        _z: f32,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        xs: f32,
        ys: f32,
        zs: f32,
        pow: f32,
    ) {
        if y_size == 1 {
            // 源 :109-143
            let mut pp = 0usize;
            let scale = 1.0f32 / pow;
            for xx in 0..x_size {
                let mut x = (_x + xx as f32) * xs + self.xo;
                let mut xf = x as i32;
                if x < xf as f32 {
                    xf -= 1;
                }
                let x_idx = (xf & 255) as usize;
                x -= xf as f32;
                let u = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);

                for zz in 0..z_size {
                    let mut z = (_z + zz as f32) * zs + self.zo;
                    let mut zf = z as i32;
                    if z < zf as f32 {
                        zf -= 1;
                    }
                    let z_idx = (zf & 255) as usize;
                    z -= zf as f32;
                    let w = z * z * z * (z * (z * 6.0 - 15.0) + 10.0);

                    // 源：A = p[X] + 0; B = p[X+1] + 0;（ySize==1 时 Y 恒为 0）
                    let a = self.p[x_idx];
                    let aa = self.p[a as usize] + z_idx as i32;
                    let b = self.p[x_idx + 1];
                    let ba = self.p[b as usize] + z_idx as i32;
                    let vv0 = lerp(
                        u,
                        Self::grad2(self.p[aa as usize], x, z),
                        Self::grad(self.p[ba as usize], x - 1.0, 0.0, z),
                    );
                    let vv2 = lerp(
                        u,
                        Self::grad(self.p[aa as usize + 1], x, 0.0, z - 1.0),
                        Self::grad(self.p[ba as usize + 1], x - 1.0, 0.0, z - 1.0),
                    );

                    let val = lerp(w, vv0, vv2);

                    buffer[pp] += val * scale;
                    pp += 1;
                }
            }
            return;
        }

        // 源 :144-196
        let mut pp = 0usize;
        let scale = 1.0f32 / pow;
        let mut y_old: i32 = -1;
        // 这些量在 `yy == 0 || Y != y_old` 时重算；初值不会被读取（源中同样如此），
        // 但必须跨迭代保留，故声明在循环外。
        #[allow(unused_assignments)]
        let (mut a, mut aa, mut ab, mut b, mut ba, mut bb) = (0i32, 0i32, 0i32, 0i32, 0i32, 0i32);
        #[allow(unused_assignments)]
        let (mut vv0, mut vv1, mut vv2, mut vv3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

        for xx in 0..x_size {
            let mut x = (_x + xx as f32) * xs + self.xo;
            let mut xf = x as i32;
            if x < xf as f32 {
                xf -= 1;
            }
            let x_idx = (xf & 255) as usize;
            x -= xf as f32;
            let u = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);

            for zz in 0..z_size {
                let mut z = (_z + zz as f32) * zs + self.zo;
                let mut zf = z as i32;
                if z < zf as f32 {
                    zf -= 1;
                }
                let z_idx = (zf & 255) as usize;
                z -= zf as f32;
                let w = z * z * z * (z * (z * 6.0 - 15.0) + 10.0);

                for yy in 0..y_size {
                    let mut y = (_y + yy as f32) * ys + self.yo;
                    let mut yf = y as i32;
                    if y < yf as f32 {
                        yf -= 1;
                    }
                    let y_idx = yf & 255;
                    y -= yf as f32;
                    let v = y * y * y * (y * (y * 6.0 - 15.0) + 10.0);

                    if yy == 0 || y_idx != y_old {
                        y_old = y_idx;
                        a = self.p[x_idx] + y_idx;
                        aa = self.p[a as usize] + z_idx as i32;
                        ab = self.p[a as usize + 1] + z_idx as i32;
                        b = self.p[x_idx + 1] + y_idx;
                        ba = self.p[b as usize] + z_idx as i32;
                        bb = self.p[b as usize + 1] + z_idx as i32;
                        vv0 = lerp(
                            u,
                            Self::grad(self.p[aa as usize], x, y, z),
                            Self::grad(self.p[ba as usize], x - 1.0, y, z),
                        );
                        vv1 = lerp(
                            u,
                            Self::grad(self.p[ab as usize], x, y - 1.0, z),
                            Self::grad(self.p[bb as usize], x - 1.0, y - 1.0, z),
                        );
                        vv2 = lerp(
                            u,
                            Self::grad(self.p[aa as usize + 1], x, y, z - 1.0),
                            Self::grad(self.p[ba as usize + 1], x - 1.0, y, z - 1.0),
                        );
                        vv3 = lerp(
                            u,
                            Self::grad(self.p[ab as usize + 1], x, y - 1.0, z - 1.0),
                            Self::grad(self.p[bb as usize + 1], x - 1.0, y - 1.0, z - 1.0),
                        );
                    }

                    let v0 = lerp(v, vv0, vv1);
                    let v1 = lerp(v, vv2, vv3);
                    let val = lerp(w, v0, v1);

                    buffer[pp] += val * scale;
                    pp += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_uses_seed_one() {
        // 源 ImprovedNoise() 内部 Random random(1)
        let a = ImprovedNoise::default();
        let mut r = Random::new(1);
        let b = ImprovedNoise::new(&mut r);
        assert_eq!(a.xo, b.xo);
        assert_eq!(a.yo, b.yo);
        assert_eq!(a.zo, b.zo);
        assert_eq!(a.p, b.p);
    }

    #[test]
    fn permutation_is_a_permutation() {
        let mut r = Random::new(42);
        let n = ImprovedNoise::new(&mut r);
        let mut seen = [false; 256];
        for i in 0..256 {
            let v = n.p[i];
            assert!((0..256).contains(&v), "p[{i}] = {v} 越界");
            assert!(!seen[v as usize], "重复值 {v}");
            seen[v as usize] = true;
        }
        // p[i+256] == p[i]
        for i in 0..256 {
            assert_eq!(n.p[i + 256], n.p[i]);
        }
    }

    #[test]
    fn grad_matches_cpp_reference_values() {
        // 真值来自 C++ 实测（build/probe/grad_probe.cpp，源 ImprovedNoise.cpp:87-95）
        // grad(h, 2, 3, 4)：
        assert_eq!(ImprovedNoise::grad(0, 2.0, 3.0, 4.0), 5.0);
        assert_eq!(ImprovedNoise::grad(1, 2.0, 3.0, 4.0), 1.0);
        assert_eq!(ImprovedNoise::grad(2, 2.0, 3.0, 4.0), -1.0);
        assert_eq!(ImprovedNoise::grad(3, 2.0, 3.0, 4.0), -5.0);
        assert_eq!(ImprovedNoise::grad(8, 2.0, 3.0, 4.0), 7.0);
        assert_eq!(ImprovedNoise::grad(12, 2.0, 3.0, 4.0), 5.0);
        assert_eq!(ImprovedNoise::grad(14, 2.0, 3.0, 4.0), 1.0);
        assert_eq!(ImprovedNoise::grad(15, 2.0, 3.0, 4.0), -7.0);
    }

    #[test]
    fn grad2_equals_grad_with_zero_y() {
        // 实测结论（C++ build/probe/grad_probe.cpp）：
        // 虽然 grad2 的 u 公式看起来不同（`(1-((h&8)>>3))*x`），
        // 但在 y=0 时它与 grad 完全等价：
        //   h<8  → grad2 u = x（h&8==0）；grad u = x
        //   h>=8 → grad2 u = 0（h&8!=0）；grad u = y = 0
        for h in 0..16 {
            let a = ImprovedNoise::grad2(h, 2.5, 4.5);
            let b = ImprovedNoise::grad(h, 2.5, 0.0, 4.5);
            assert_eq!(a.to_bits(), b.to_bits(), "h={h}: grad2 应等于 grad(y=0)");
        }
        // 对照 C++ 实测的具体值
        assert_eq!(ImprovedNoise::grad2(0, 2.0, 4.0), 2.0);
        assert_eq!(ImprovedNoise::grad2(8, 2.0, 4.0), 4.0);
    }

    #[test]
    fn noise_is_deterministic_for_same_seed() {
        let mut r1 = Random::new(7);
        let mut r2 = Random::new(7);
        let n1 = ImprovedNoise::new(&mut r1);
        let n2 = ImprovedNoise::new(&mut r2);
        for i in 0..100 {
            let x = i as f32 * 0.3;
            assert_eq!(
                n1.noise(x, x * 2.0, x * 3.0).to_bits(),
                n2.noise(x, x * 2.0, x * 3.0).to_bits()
            );
        }
    }

    #[test]
    fn noise_at_integer_lattice_is_zero() {
        // Perlin 噪声在整数格点上梯度插值结果为 0（经典性质，可用于自检）
        let mut r = Random::new(99);
        let n = ImprovedNoise::new(&mut r);
        // 注意 xo/yo/zo 是随机偏移，故需减去偏移后再取整
        for i in -5..5 {
            let x = i as f32 - n.xo;
            let y = 3.0 - n.yo;
            let z = 1.0 - n.zo;
            let v = n.noise(x, y, z);
            assert!(v.abs() < 1e-5, "格点噪声应为 0，实际 {v}");
        }
    }
}
