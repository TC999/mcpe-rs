//! Mth golden 对拍（PORT-CORE-002）：
//! `tests/golden/mth/*.json` 由 C++ 参考实现（`cpp/tools/golden/`）生成，
//! 本测试断言 Rust 侧 `mc_core::mth` 与之**逐位相等**（04 §4，L1 / 容差 0）。

use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_golden(relative: &str) -> String {
    let path = workspace_root().join("tests/golden").join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()))
}

fn f32_from_hex(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s.trim(), 16).expect("hex f32 bits"))
}

/// 从形如 `{"in": "3f800000", "out": 1}` 的行里取出 (in_bits, out_i32)。
fn parse_int_cases(json: &str, key: &str) -> Vec<(f32, i32)> {
    let mut out = Vec::new();
    let mut in_section = false;
    for line in json.lines() {
        let t = line.trim();
        if t.starts_with(&format!("\"{key}\"")) {
            in_section = true;
            continue;
        }
        if !in_section {
            continue;
        }
        if t.starts_with(']') {
            break;
        }
        if let Some(rest) = t.strip_prefix("{\"in\": \"") {
            let (bits, rest) = rest.split_once("\", \"out\": ").expect("in/out split");
            let val: i32 = rest
                .trim_end_matches(['}', ','].as_ref())
                .trim()
                .parse()
                .expect("int out");
            out.push((f32_from_hex(bits), val));
        }
    }
    out
}

/// 从形如 `{"in": "3f800000", "out": "3f800000"}` 的行里取出 (in, out) 位模式对。
fn parse_float_cases(json: &str, key: &str) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut in_section = false;
    for line in json.lines() {
        let t = line.trim();
        if t.starts_with(&format!("\"{key}\"")) {
            in_section = true;
            continue;
        }
        if !in_section {
            continue;
        }
        if t.starts_with(']') {
            break;
        }
        if let Some(rest) = t.strip_prefix("{\"in\": \"") {
            let (in_bits, rest) = rest.split_once("\", \"out\": \"").expect("in/out split");
            let out_bits = rest.trim_end_matches(['\"', '}', ','].as_ref());
            out.push((f32_from_hex(in_bits), f32_from_hex(out_bits)));
        }
    }
    out
}

#[test]
fn sin_table_matches_cpp_reference_bit_for_bit() {
    mc_core::mth::init_mth();
    let json = read_golden("mth/sin_table.json");

    let mut count = 0usize;
    for (i, line) in json.lines().enumerate() {
        let t = line.trim().trim_end_matches(',');
        if !t.starts_with('"') {
            continue;
        }
        let bits = t.trim_matches('"');
        let expected = f32_from_hex(bits);

        // 用与 C++ 相同的自变量构造：x = i / _sinScale
        let scale = 65536.0f32 / (2.0f32 * mc_core::mth::PI);
        let x = (count as f32) / scale;
        let actual = mc_core::mth::sin(x);

        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "sin 表第 {count} 项不一致（x 位模式 {:08x}）",
            x.to_bits()
        );
        count += 1;
        let _ = i;
    }
    assert_eq!(count, 65536, "sin 表项数应为 65536");
}

#[test]
fn floor_matches_cpp_reference() {
    let json = read_golden("mth/cases.json");
    let cases = parse_int_cases(&json, "floor");
    assert!(!cases.is_empty());
    for (input, expected) in cases {
        assert_eq!(mc_core::mth::floor(input), expected, "floor({input})");
    }
}

#[test]
fn inv_sqrt_matches_cpp_reference() {
    let json = read_golden("mth/cases.json");
    let cases = parse_float_cases(&json, "invSqrt");
    assert!(!cases.is_empty());
    for (input, expected) in cases {
        let actual = mc_core::mth::inv_sqrt(input);
        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "invSqrt({input}) 位模式不一致"
        );
    }
}

#[test]
fn sqrt_matches_cpp_reference() {
    let json = read_golden("mth/cases.json");
    let cases = parse_float_cases(&json, "sqrt");
    assert!(!cases.is_empty());
    for (input, expected) in cases {
        let actual = mc_core::mth::sqrt(input);
        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "sqrt({input}) 位模式不一致"
        );
    }
}

#[test]
fn int_floor_div_matches_cpp_reference() {
    let json = read_golden("mth/cases.json");
    let mut in_section = false;
    let mut count = 0;
    for line in json.lines() {
        let t = line.trim();
        if t.starts_with("\"intFloorDiv\"") {
            in_section = true;
            continue;
        }
        if !in_section {
            continue;
        }
        if t.starts_with(']') {
            break;
        }
        if let Some(rest) = t.strip_prefix("{\"a\": ") {
            let (a_s, rest) = rest.split_once(", \"b\": ").expect("a/b split");
            let (b_s, rest) = rest.split_once(", \"out\": ").expect("b/out split");
            let out_s = rest.trim_end_matches(['}', ','].as_ref());
            let a: i32 = a_s.trim().parse().expect("a");
            let b: i32 = b_s.trim().parse().expect("b");
            let expected: i32 = out_s.trim().parse().expect("out");
            assert_eq!(
                mc_core::mth::int_floor_div(a, b),
                expected,
                "intFloorDiv({a}, {b})"
            );
            count += 1;
        }
    }
    assert!(count > 0, "intFloorDiv 用例为空");
}
