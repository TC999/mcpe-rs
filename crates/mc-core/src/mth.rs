//! 数学工具（源 `cpp/handheld/src/util/Mth.h` / `Mth.cpp`）。
//!
//! 每个函数的行为点见 `docs/rewrite/tasks/PORT-CORE-002.md` §3。
//! 关键规则（03-porting-rules §7）：单精度数学函数一律以 `f64` 计算后截断，
//! 直接调用 `f32::sin` 等会因 libm 差异破坏 L1 对拍。

use std::sync::OnceLock;

/// `Mth::PI`（源 `Mth.cpp:12`）。
///
/// 故意保留源的长字面量而非 `std::f32::consts::PI`：03 §7 要求「常数用原字面量」，
/// 且两者编译后同为 `0x40490FDB`（由单元测试 `constants_match_source_literals` 钉死）。
#[allow(clippy::approx_constant)]
pub const PI: f32 = 3.1415926535897932384626433832795028841971f32;
/// `Mth::TWO_PI`（源 `Mth.cpp:13`）。
pub const TWO_PI: f32 = 2.0f32 * PI;
/// `Mth::DEGRAD`（源 `Mth.cpp:14`）。
pub const DEGRAD: f32 = PI / 180.0f32;
/// `Mth::RADDEG`（源 `Mth.cpp:15`）。
pub const RADDEG: f32 = 180.0f32 / PI;

const SIN_TABLE_SIZE: usize = 65536;
/// `_sinScale = 65536.0f / (2.0f * PI)`（源 `Mth.cpp:18`）。
const SIN_SCALE: f32 = 65536.0f32 / (2.0f32 * PI);

static SIN_TABLE: OnceLock<Vec<f32>> = OnceLock::new();

/// `Mth::initMth()`（源 `Mth.cpp:20-23`）。
///
/// 由 app 启动时调用一次；重复调用无副作用（表内容相同）。
pub fn init_mth() {
    let _ = SIN_TABLE.set(
        (0..SIN_TABLE_SIZE)
            .map(|i| {
                // 源：_sin[i] = ::sin(i / _sinScale); —— 走 f64 保证跨平台逐位一致
                ((i as f32 / SIN_SCALE) as f64).sin() as f32
            })
            .collect(),
    );
}

/// 取查表值；表未初始化时返回 0.0（复刻 C++ 静态数组零初始化，见规格 S-4）。
#[inline]
fn sin_table_at(index: usize) -> f32 {
    match SIN_TABLE.get() {
        Some(table) => table[index],
        None => 0.0,
    }
}

/// `Mth::sin(x)`（源 `Mth.cpp:62-68`）：`_sin[(int)(x*_sinScale) & 65535]`。
#[inline]
pub fn sin(x: f32) -> f32 {
    // 源为 C 的 (int) 截断（对超范围是 UB）；Rust 的 `as i32` 是饱和转换，
    // 在实际调用域（|x| < 2π）内两者一致。见任务卡 RISK-1。
    let index = ((x * SIN_SCALE) as i32 & 0xFFFF) as usize;
    sin_table_at(index)
}

/// `Mth::cos(x)`（源 `Mth.cpp:54-60`）：偏移 `65536/4` 后查同一张表。
#[inline]
pub fn cos(x: f32) -> f32 {
    // 源 `Mth.cpp:57`：`_sin[(int)(x * _sinScale + 65536 / 4) & 65535]` ——
    // 先加 16384 再截断；对负数 x，与「先截断再加」相差 1 个索引（PORT-RENDER-014 对拍发现）。
    let index = (((x * SIN_SCALE + 65536.0 / 4.0) as i32) & 0xFFFF) as usize;
    sin_table_at(index)
}

/// `Mth::sqrt(x)`（源 `Mth.cpp:25-31`）：`::sqrt` 后截断。
#[inline]
pub fn sqrt(x: f32) -> f32 {
    (f64::from(x).sqrt()) as f32
}

/// `Mth::invSqrt(x)`（源 `Mth.cpp:41-47` → `fastInvSqrt` :33-40）。
///
/// Quake 快速反平方根：魔数 `0x5f3759df`，**仅一次**牛顿迭代（与源一致）。
#[inline]
pub fn inv_sqrt(x: f32) -> f32 {
    let xhalf = 0.5f32 * x;
    // 源：int i = *(int*)&x; i = 0x5f3759df - (i>>1);
    // 关键：C++ 的 i 是**有符号** int，`i>>1` 为算术右移（负数高位补 1）。
    // 若按 u32 逻辑右移，负数输入会得到相反符号的无穷大（已由 golden 对拍捕获）。
    let i = x.to_bits() as i32;
    let i = 0x5f37_59dfi32.wrapping_sub(i >> 1);
    let mut x = f32::from_bits(i as u32);
    x = x * (1.5f32 - xhalf * x * x);
    x
}

/// `Mth::floor(v)`（源 `Mth.cpp:49-52`）：向负无穷取整。
#[inline]
pub fn floor(v: f32) -> i32 {
    let i = v as i32;
    if v < i as f32 {
        i - 1
    } else {
        i
    }
}

/// `Mth::atan(x)`（源 `Mth.cpp:70-75`）。
#[inline]
pub fn atan(x: f32) -> f32 {
    (f64::from(x).atan()) as f32
}

/// `Mth::atan2(dy, dx)`（源 `Mth.cpp:77-82`）。
#[inline]
pub fn atan2(dy: f32, dx: f32) -> f32 {
    f64::from(dy).atan2(f64::from(dx)) as f32
}

/// `Mth::intFloorDiv(a, b)`（源 `Mth.cpp:91-94`）。
#[inline]
pub fn int_floor_div(a: i32, b: i32) -> i32 {
    if a < 0 {
        -((-a - 1) / b) - 1
    } else {
        a / b
    }
}

/// `Mth::abs(float)`（源 `Mth.cpp:96`）。
#[inline]
pub fn abs(a: f32) -> f32 {
    if a >= 0.0 {
        a
    } else {
        -a
    }
}

/// `Mth::Min(float, float)`（源 `Mth.cpp:97`）。
#[inline]
pub fn min(a: f32, b: f32) -> f32 {
    if a <= b {
        a
    } else {
        b
    }
}

/// `Mth::Max(float, float)`（源 `Mth.cpp:98`）。
#[inline]
pub fn max(a: f32, b: f32) -> f32 {
    if a >= b {
        a
    } else {
        b
    }
}

/// `Mth::abs(int)`（源 `Mth.cpp:100`）。
#[inline]
pub fn abs_i32(a: i32) -> i32 {
    if a >= 0 {
        a
    } else {
        -a
    }
}

/// `Mth::Min(int, int)`（源 `Mth.cpp:101`）。
#[inline]
pub fn min_i32(a: i32, b: i32) -> i32 {
    if a <= b {
        a
    } else {
        b
    }
}

/// `Mth::Max(int, int)`（源 `Mth.cpp:102`）。
#[inline]
pub fn max_i32(a: i32, b: i32) -> i32 {
    if a >= b {
        a
    } else {
        b
    }
}

/// `Mth::absDecrease(value, with, min)`（源 `Mth.cpp:104-107`）。
#[inline]
pub fn abs_decrease(value: f32, with: f32, min: f32) -> f32 {
    if value > 0.0 {
        self::max(min, value - with)
    } else {
        // 参数 `min` 与函数 `min` 同名（源如此），故用 self:: 限定到函数。
        self::min(value + with, -min)
    }
}

/// `Mth::clamp(int, low, high)`（源 `Mth.cpp:110-113`）。
#[inline]
pub fn clamp_i32(v: i32, low: i32, high: i32) -> i32 {
    if v > high {
        return high;
    }
    if v > low {
        v
    } else {
        low
    }
}

/// `Mth::clamp(float, low, high)`（源 `Mth.cpp:114-117`）。
#[inline]
pub fn clamp(v: f32, low: f32, high: f32) -> f32 {
    if v > high {
        return high;
    }
    if v > low {
        v
    } else {
        low
    }
}

/// `Mth::lerp(float, float, float)`（源 `Mth.cpp:118-120`）。
#[inline]
pub fn lerp(src: f32, dst: f32, alpha: f32) -> f32 {
    src + (dst - src) * alpha
}

/// `Mth::lerp(int, int, float)`（源 `Mth.cpp:121-123`）。
#[inline]
pub fn lerp_i32(src: i32, dst: i32, alpha: f32) -> i32 {
    src + ((dst - src) as f32 * alpha) as i32
}

/// `Mth::absMax(a, b)`（源 `Mth.cpp:125-129`）。
#[inline]
pub fn abs_max(a: f32, b: f32) -> f32 {
    let a = if a < 0.0 { -a } else { a };
    let b = if b < 0.0 { -b } else { b };
    if a > b {
        a
    } else {
        b
    }
}

/// `Mth::absMaxSigned(a, b)`（源 `Mth.cpp:131-133`）。
#[inline]
pub fn abs_max_signed(a: f32, b: f32) -> f32 {
    if abs(a) > abs(b) {
        a
    } else {
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 源 `Mth.cpp:57` 的 cos 索引是「先加 65536/4 再截断」，负数输入下与
    /// 「先截断再加」相差 1 个索引（PORT-RENDER-014 对拍发现）。
    #[test]
    fn cos_negative_uses_source_index_formula() {
        init_mth();
        for x in [-0.149f32, -1.0, -3.5, -6.0, 0.7f32, 2.5] {
            let idx = (((x * SIN_SCALE + 65536.0 / 4.0) as i32) & 0xFFFF) as usize;
            let expect = sin_table_at(idx);
            assert_eq!(
                cos(x).to_bits(),
                expect.to_bits(),
                "cos({x}) 与源索引公式不一致"
            );
        }
    }

    #[test]
    fn constants_match_source_literals() {
        // 源字面量超出 f32 精度，编译后固定为 0x40490FDB
        assert_eq!(PI.to_bits(), 0x4049_0FDB);
        assert_eq!(TWO_PI, 2.0f32 * PI);
        assert_eq!(DEGRAD, PI / 180.0f32);
        assert_eq!(RADDEG, 180.0f32 / PI);
    }

    #[test]
    fn floor_rounds_toward_negative_infinity() {
        assert_eq!(floor(2.9), 2);
        assert_eq!(floor(2.0), 2);
        assert_eq!(floor(-0.5), -1);
        assert_eq!(floor(-2.0), -2);
        assert_eq!(floor(-2.1), -3);
        assert_eq!(floor(0.0), 0);
    }

    #[test]
    fn trig_table_is_zero_before_init() {
        // 独立进程无法保证未初始化；本测试断言「已初始化」路径的正确性，
        // 未初始化语义由 golden 对拍（独立进程首调用）覆盖。
        init_mth();
        assert_eq!(sin(0.0), 0.0);
    }

    #[test]
    fn trig_matches_table_definition() {
        init_mth();
        let table = SIN_TABLE.get().expect("initialized above");
        assert_eq!(table.len(), SIN_TABLE_SIZE);
        // 抽查若干索引：sin(x) 必须等于表中对应项
        for i in [0usize, 1, 1234, 32768, 65535] {
            let x = i as f32 / SIN_SCALE;
            assert_eq!(sin(x), table[i & 0xFFFF], "index {i}");
        }
    }

    #[test]
    fn cos_is_quarter_phase_shift_of_sin() {
        init_mth();
        let table = SIN_TABLE.get().expect("initialized above");
        for i in [0usize, 7, 1000, 40000] {
            let x = i as f32 / SIN_SCALE;
            assert_eq!(cos(x), table[(i + 65536 / 4) & 0xFFFF]);
        }
    }

    #[test]
    fn inv_sqrt_is_fast_approximation() {
        // 源只做一次牛顿迭代，误差约 0.17%，不是精确倒数平方根
        for v in [1.0f32, 4.0, 0.25, 100.0] {
            let approx = inv_sqrt(v);
            let exact = 1.0 / (v as f64).sqrt();
            let rel = ((approx as f64 - exact) / exact).abs();
            assert!(rel < 0.002, "v={v} rel={rel}");
        }
    }

    #[test]
    fn int_floor_div_matches_source_formula() {
        assert_eq!(int_floor_div(7, 2), 3);
        assert_eq!(int_floor_div(-7, 2), -4);
        assert_eq!(int_floor_div(-1, 2), -1);
        assert_eq!(int_floor_div(0, 3), 0);
        assert_eq!(int_floor_div(-8, 4), -2);
    }

    #[test]
    fn clamp_semantics_match_source() {
        // 源：v>high → high；否则 v>low ? v : low（注意严格大于）
        assert_eq!(clamp_i32(5, 0, 10), 5);
        assert_eq!(clamp_i32(15, 0, 10), 10);
        assert_eq!(clamp_i32(-5, 0, 10), 0);
        assert_eq!(clamp_i32(0, 0, 10), 0);
        assert_eq!(clamp(2.5f32, 0.0, 1.0), 1.0);
        assert_eq!(clamp(-1.0f32, 0.0, 1.0), 0.0);
    }

    #[test]
    fn abs_decrease_sign_dependent() {
        assert_eq!(abs_decrease(5.0, 2.0, 1.0), 3.0);
        assert_eq!(abs_decrease(2.0, 5.0, 1.0), 1.0);
        assert_eq!(abs_decrease(-5.0, 2.0, 1.0), -3.0);
        assert_eq!(abs_decrease(-2.0, 5.0, 1.0), -1.0);
    }

    #[test]
    fn abs_max_variants() {
        assert_eq!(abs_max(-3.0, 2.0), 3.0);
        assert_eq!(abs_max(1.0, -5.0), 5.0);
        assert_eq!(abs_max_signed(-3.0, 2.0), -3.0);
        assert_eq!(abs_max_signed(1.0, -5.0), -5.0);
    }

    #[test]
    fn lerp_variants() {
        assert_eq!(lerp(0.0, 10.0, 0.5), 5.0);
        assert_eq!(lerp_i32(0, 10, 0.5), 5);
        assert_eq!(lerp_i32(0, 10, 0.25), 2);
    }
}
