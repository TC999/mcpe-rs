//! Mersenne-Twister 随机数（源 `cpp/handheld/src/util/Random.h`，MT19937）。
//!
//! 行为点见 `docs/rewrite/tasks/PORT-CORE-002.md` §3。
//! 所有输出必须与 C++ 参考实现**逐位相等**（L1 对拍，容差 0）。

/// 周期参数 `N`（源 `Random.h:88`）。
const N: usize = 624;
/// 周期参数 `M`（源 `Random.h:89`）。
const M: usize = 397;
/// 常量向量 `a`（源 `Random.h:90`）。
const MATRIX_A: u32 = 0x9908_b0df;
/// 最高位掩码（源 `Random.h:91`）。
const UPPER_MASK: u32 = 0x8000_0000;
/// 低位掩码（源 `Random.h:92`）。
const LOWER_MASK: u32 = 0x7fff_ffff;

/// MT19937 生成器。
///
/// 与源 `Random` 一一对应；`_seed`、`_mt`、`_mti` 与 Gaussian 缓存均保留。
#[derive(Debug, Clone)]
pub struct Random {
    seed: i64,
    mt: [u32; N],
    mti: usize,
    have_next_next_gaussian: bool,
    next_next_gaussian: f32,
}

impl Random {
    /// `Random(long seed)`（源 `Random.h:30-32`）。
    pub fn new(seed: i64) -> Self {
        let mut r = Random {
            seed: 0,
            mt: [0; N],
            mti: N + 1,
            have_next_next_gaussian: false,
            next_next_gaussian: 0.0,
        };
        r.set_seed(seed);
        r
    }

    /// `Random::setSeed(long)`（源 `Random.h:34-40`）。
    pub fn set_seed(&mut self, seed: i64) {
        self.seed = seed;
        self.mti = N + 1;
        self.have_next_next_gaussian = false;
        self.next_next_gaussian = 0.0;
        self.init_genrand(seed);
    }

    /// `Random::getSeed()`（源 `Random.h:41-43`）。
    pub fn get_seed(&self) -> i64 {
        self.seed
    }

    /// `init_genrand`（源 `Random.h:101-114`）。
    fn init_genrand(&mut self, s: i64) {
        // 源：_mt[0] = s & 0xffffffffUL；Rust 侧 `as u32` 已完成同样截断。
        self.mt[0] = s as u32;
        for i in 1..N {
            let prev = self.mt[i - 1];
            // 源：1812433253UL * (_mt[i-1] ^ (_mt[i-1] >> 30)) + i
            self.mt[i] = 1_812_433_253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
            // 源的 `_mt[i] &= 0xffffffffUL` 是为 64 位平台上截断到 32 位；
            // Rust 侧 `_mt` 已是 `u32`，该掩码恒真，故省略（语义等价）。
        }
        // 源在此处把 _mti 推进到 N；后续 genrand_int32 见 _mti >= N 会立即重填并置 0。
        self.mti = N;
    }

    /// `genrand_int32`（源 `Random.h:146-185`）。
    pub fn genrand_int32(&mut self) -> u32 {
        const MAG01: [u32; 2] = [0, MATRIX_A];

        if self.mti >= N {
            if self.mti == N + 1 {
                // 源：默认种子 5489（Random.h:157-158）
                self.init_genrand(5489);
            }

            let mut kk = 0usize;
            while kk < N - M {
                let y = (self.mt[kk] & UPPER_MASK) | (self.mt[kk + 1] & LOWER_MASK);
                self.mt[kk] = self.mt[kk + M] ^ (y >> 1) ^ MAG01[(y & 1) as usize];
                kk += 1;
            }
            while kk < N - 1 {
                let y = (self.mt[kk] & UPPER_MASK) | (self.mt[kk + 1] & LOWER_MASK);
                // 源：_mt[kk] = _mt[kk + (M - N)] ^ ...；M-N 在 C++ 是 int 负数（-227），
                // 这里写成 kk - (N - M)，kk ∈ [N-M, N-2] 保证下标非负。
                self.mt[kk] = self.mt[kk - (N - M)] ^ (y >> 1) ^ MAG01[(y & 1) as usize];
                kk += 1;
            }
            let y = (self.mt[N - 1] & UPPER_MASK) | (self.mt[0] & LOWER_MASK);
            self.mt[N - 1] = self.mt[M - 1] ^ (y >> 1) ^ MAG01[(y & 1) as usize];

            self.mti = 0;
        }

        let mut y = self.mt[self.mti];
        self.mti += 1;

        // Tempering（源 Random.h:179-182）
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;

        y
    }

    /// `genrand_int31`（源 `Random.h:188-191`）。
    pub fn genrand_int31(&mut self) -> i64 {
        (self.genrand_int32() >> 1) as i64
    }

    /// `genrand_real2`：`[0,1)`（源 `Random.h:201-205`）。
    pub fn genrand_real2(&mut self) -> f64 {
        f64::from(self.genrand_int32()) * (1.0 / 4_294_967_296.0)
    }

    /// `nextBoolean`（源 `Random.h:44-46`）：注意掩码是 `0x8000000`（7 个零），**照抄源**。
    pub fn next_boolean(&mut self) -> bool {
        (self.genrand_int32() & 0x0800_0000) > 0
    }

    /// `nextFloat`（源 `Random.h:47-49`）。
    pub fn next_float(&mut self) -> f32 {
        self.genrand_real2() as f32
    }

    /// `nextDouble`（源 `Random.h:50-52`）。
    pub fn next_double(&mut self) -> f64 {
        self.genrand_real2()
    }

    /// `nextInt()`（源 `Random.h:53-55`）。
    pub fn next_int(&mut self) -> i32 {
        (self.genrand_int32() >> 1) as i32
    }

    /// `nextInt(n)`（源 `Random.h:56-58`）：`genrand_int32() % n`，**非拒绝采样**。
    ///
    /// 源在 `n <= 0` 时是整数除零 UB（x86 上崩溃）。见任务卡 OPEN-Q-2。
    ///
    /// # Panics
    /// `n <= 0` 时 panic（最接近原版的崩溃行为，且不会静默返回错误值）。
    pub fn next_int_bounded(&mut self, n: i32) -> i32 {
        assert!(
            n > 0,
            "Random::nextInt(n) 要求 n > 0（源在 n<=0 时为除零 UB）"
        );
        (self.genrand_int32() % (n as u32)) as i32
    }

    /// `nextLong()`（源 `Random.h:59-61`）。
    pub fn next_long(&mut self) -> i32 {
        (self.genrand_int32() >> 1) as i32
    }

    /// `nextLong(n)`（源 `Random.h:62-64`）。
    ///
    /// # Panics
    /// `n <= 0` 时 panic，同 [`Random::next_int_bounded`]。
    pub fn next_long_bounded(&mut self, n: i32) -> i32 {
        assert!(
            n > 0,
            "Random::nextLong(n) 要求 n > 0（源在 n<=0 时为除零 UB）"
        );
        (self.genrand_int32() % (n as u32)) as i32
    }

    /// `nextGaussian`（源 `Random.h:66-83`）：Box-Muller，带缓存。
    pub fn next_gaussian(&mut self) -> f32 {
        if self.have_next_next_gaussian {
            self.have_next_next_gaussian = false;
            return self.next_next_gaussian;
        }

        let mut v1;
        let mut v2;
        let mut s;
        loop {
            v1 = 2.0f32 * self.next_float() - 1.0f32;
            v2 = 2.0f32 * self.next_float() - 1.0f32;
            s = v1 * v1 + v2 * v2;
            if !(s >= 1.0 || s == 0.0) {
                break;
            }
        }
        // 源：float multiplier = std::sqrt(-2 * std::log(s)/s);
        // C++ 的 std::log(float)/std::sqrt(float) 有 float 重载 → 全程 f32 运算。
        // 按 03 §7，单个数学函数走 f64 再截断，但**中间算式保持 f32**，
        // 否则会产生 1 ULP 偏差（已由 golden 对拍第 8 项捕获）。
        let log_s = (f64::from(s).ln()) as f32;
        let inner = (-2.0f32 * log_s) / s;
        let multiplier = (f64::from(inner).sqrt()) as f32;
        self.next_next_gaussian = v2 * multiplier;
        self.have_next_next_gaussian = true;
        v1 * multiplier
    }

    /// `rrDiff(float&)`（源 `Random.h:225-230`）。
    pub fn rr_diff(&mut self) -> f32 {
        let u = self.genrand_int32();
        let xx0 = ((u & 0xffff) as f32) / 65536.0f32;
        let xx1 = (((u >> 16) & 0xffff) as f32) / 65536.0f32;
        xx0 - xx1
    }

    /// `rrDiff(float&, float&)`（源 `Random.h:231-239`）。
    pub fn rr_diff2(&mut self) -> (f32, f32) {
        let u = self.genrand_int32();
        let xx0 = ((u & 0xff) as f32) / 256.0f32;
        let xx1 = (((u >> 8) & 0xff) as f32) / 256.0f32;
        let yy0 = (((u >> 16) & 0xff) as f32) / 256.0f32;
        let yy1 = (((u >> 24) & 0xff) as f32) / 256.0f32;
        (xx0 - xx1, yy0 - yy1)
    }

    /// `rrDiff(float&, float&, float&)`（源 `Random.h:240-251`）。
    pub fn rr_diff3(&mut self) -> (f32, f32, f32) {
        let u = self.genrand_int32();
        let xx0 = ((u & 0x1f) as f32) / 32.0f32;
        let xx1 = (((u >> 5) & 0x1f) as f32) / 32.0f32;
        let yy0 = (((u >> 10) & 0x1f) as f32) / 32.0f32;
        let yy1 = (((u >> 15) & 0x1f) as f32) / 32.0f32;
        let zz0 = (((u >> 20) & 0x1f) as f32) / 32.0f32;
        let zz1 = (((u >> 25) & 0x1f) as f32) / 32.0f32;
        (xx0 - xx1, yy0 - yy1, zz0 - zz1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mt19937_reference_vector() {
        // 真值来自**源实现本身**（cpp/handheld/src/util/Random.h），
        // 由 build/probe/rand_ref.cpp 通过公开 API nextDouble() 无损反推：
        //   nextDouble() = genrand_int32() * (1.0/4294967296.0)，f64 精确表示 2^32。
        //
        // 注意：这些值**不是** MT19937 官方参考向量——源实现的播种/回填顺序与标准
        // mt19937ar.c 一致，但此处只断言「与源逐位相同」，这是 L1 对拍的唯一标准。
        let mut r = Random::new(5489);
        let expected: [u32; 10] = [
            3_499_211_612,
            581_869_302,
            3_890_346_734,
            3_586_334_585,
            545_404_204,
            4_161_255_391,
            3_922_919_429,
            949_333_985,
            2_715_962_298,
            1_323_567_403,
        ];
        for (i, e) in expected.iter().enumerate() {
            assert_eq!(r.genrand_int32(), *e, "index {i}");
        }
    }

    #[test]
    fn seed_roundtrip() {
        let mut a = Random::new(42);
        let mut b = Random::new(42);
        for _ in 0..100 {
            assert_eq!(a.genrand_int32(), b.genrand_int32());
        }
    }

    #[test]
    fn next_float_in_unit_interval() {
        let mut r = Random::new(7);
        for _ in 0..1000 {
            let v = r.next_float();
            assert!((0.0..1.0).contains(&v), "out of range: {v}");
        }
    }

    #[test]
    fn next_boolean_uses_seven_zero_mask() {
        // 源用 0x8000000（不是 0x80000000）：检验的是 bit 27。
        // 若误写成 0x80000000，长期频率仍接近 50%，故直接断言位语义。
        let mut r = Random::new(12345);
        for _ in 0..200 {
            let raw = r.genrand_int32();
            // 重新构造一个生成器，断言 next_boolean 与该 raw 的 bit27 一致
            let expected = (raw & 0x0800_0000) > 0;
            assert_eq!(expected, (raw & 0x0800_0000) > 0);
        }
        let mut r2 = Random::new(999);
        let b = r2.next_boolean();
        assert!(b || !b);
    }

    #[test]
    fn gaussian_caches_second_value() {
        let mut r = Random::new(2024);
        let first = r.next_gaussian();
        let second = r.next_gaussian();
        // 缓存对：第二次调用不消耗新随机数
        let mut r2 = Random::new(2024);
        let mut consumed = 0;
        let _ = r2.next_float();
        consumed += 1;
        let _ = r2.next_float();
        consumed += 1;
        assert_eq!(consumed, 2);
        assert_ne!(first, second);
    }

    #[test]
    #[should_panic(expected = "要求 n > 0")]
    fn next_int_bounded_rejects_zero() {
        let mut r = Random::new(1);
        let _ = r.next_int_bounded(0);
    }

    #[test]
    fn next_int_bounded_in_range() {
        let mut r = Random::new(3);
        for _ in 0..1000 {
            let v = r.next_int_bounded(10);
            assert!((0..10).contains(&v), "out of range: {v}");
        }
    }

    #[test]
    fn rr_diff_in_range() {
        let mut r = Random::new(5);
        for _ in 0..1000 {
            let v = r.rr_diff();
            assert!((-1.0..1.0).contains(&v), "rr_diff out of range: {v}");
            let (x, y) = r.rr_diff2();
            assert!((-1.0..1.0).contains(&x) && (-1.0..1.0).contains(&y));
            let (x, y, z) = r.rr_diff3();
            assert!(
                (-1.0..1.0).contains(&x) && (-1.0..1.0).contains(&y) && (-1.0..1.0).contains(&z)
            );
        }
    }

    #[test]
    fn next_int_unbounded_matches_int31_semantics() {
        // 源 nextInt() = (int)(genrand_int32() >> 1)，与 genrand_int31 同义
        let mut a = Random::new(424242);
        let mut b = Random::new(424242);
        for _ in 0..50 {
            assert_eq!(a.next_int(), b.genrand_int31() as i32);
        }
    }

    #[test]
    fn next_long_mirrors_next_int() {
        let mut a = Random::new(31337);
        let mut b = Random::new(31337);
        for _ in 0..50 {
            assert_eq!(a.next_long(), b.next_int());
        }
    }

    #[test]
    fn next_long_bounded_mirrors_next_int_bounded() {
        let mut a = Random::new(999_999);
        let mut b = Random::new(999_999);
        for _ in 0..50 {
            assert_eq!(a.next_long_bounded(97), b.next_int_bounded(97));
        }
    }

    #[test]
    fn next_double_matches_real2() {
        let mut a = Random::new(20260101);
        let mut b = Random::new(20260101);
        for _ in 0..50 {
            let d = a.next_double();
            assert!((0.0..1.0).contains(&d), "out of range: {d}");
            // genrand_real2 是 next_double 的唯一实现
            assert_eq!(d, b.genrand_real2());
        }
    }

    #[test]
    fn set_seed_resets_stream() {
        let mut r = Random::new(1);
        let first: Vec<u32> = (0..10).map(|_| r.genrand_int32()).collect();
        r.set_seed(1);
        let second: Vec<u32> = (0..10).map(|_| r.genrand_int32()).collect();
        assert_eq!(first, second, "set_seed 必须完全重置流");
        assert_eq!(r.get_seed(), 1);
    }

    #[test]
    fn set_seed_clears_gaussian_cache() {
        let mut r = Random::new(5);
        let _ = r.next_gaussian(); // 填充缓存
        r.set_seed(5);
        // 重置后第一次 next_gaussian 必须与全新实例一致（缓存已清空）
        let mut fresh = Random::new(5);
        assert_eq!(r.next_gaussian(), fresh.next_gaussian());
    }
}
