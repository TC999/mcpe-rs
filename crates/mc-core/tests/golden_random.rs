//! Random golden 对拍（PORT-CORE-002）：
//! `tests/golden/random/cases.json` 由 C++ 参考实现（源 `util/Random.h`）生成，
//! 本测试断言 Rust 侧 `mc_core::random::Random` 与之**逐位相等**（04 §4，L1 / 容差 0）。

use mc_core::random::Random;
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

/// 解析 `"genrand_int32_seed5489": [ ... ]` 的整数序列。
fn parse_u32_sequence(json: &str, key: &str) -> Vec<u32> {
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
        let v = t.trim_end_matches(',');
        if let Ok(n) = v.parse::<u32>() {
            out.push(n);
        }
    }
    out
}

#[derive(Debug)]
struct ApiRow {
    next_float: f32,
    next_int_1000: i32,
    next_boolean: bool,
    next_gaussian: f32,
}

fn parse_api_rows(json: &str) -> Vec<ApiRow> {
    let mut out = Vec::new();
    let mut in_section = false;
    for line in json.lines() {
        let t = line.trim();
        if t.starts_with("\"api_seed12345\"") {
            in_section = true;
            continue;
        }
        if !in_section {
            continue;
        }
        if t.starts_with(']') {
            break;
        }
        // 键序（字典序）：nextBoolean < nextFloat < nextGaussian < nextInt1000
        if let Some(rest) = t.strip_prefix("{\"nextBoolean\": ") {
            let (b_s, rest) = rest
                .split_once(", \"nextFloat\": \"")
                .expect("bool/float split");
            let (f_s, rest) = rest
                .split_once("\", \"nextGaussian\": \"")
                .expect("float/gauss split");
            let (g_s, rest) = rest
                .split_once("\", \"nextInt1000\": ")
                .expect("gauss/int split");
            let i_s = rest.trim_end_matches(['}', ','].as_ref());
            out.push(ApiRow {
                next_boolean: b_s.trim() == "true",
                next_float: f32_from_hex(f_s),
                next_gaussian: f32_from_hex(g_s),
                next_int_1000: i_s.trim().parse().expect("int"),
            });
        }
    }
    out
}

#[test]
fn genrand_sequence_matches_cpp_reference() {
    let json = read_golden("random/cases.json");
    let expected = parse_u32_sequence(&json, "genrand_int32_seed5489");
    assert_eq!(expected.len(), 1000, "golden 序列长度");

    let mut r = Random::new(5489);
    for (i, e) in expected.iter().enumerate() {
        assert_eq!(r.genrand_int32(), *e, "genrand_int32 第 {i} 项");
    }
}

#[test]
fn api_sequence_matches_cpp_reference() {
    let json = read_golden("random/cases.json");
    let rows = parse_api_rows(&json);
    assert_eq!(rows.len(), 200, "golden API 行数");

    let mut r = Random::new(12345);
    for (i, row) in rows.iter().enumerate() {
        let f = r.next_float();
        assert_eq!(f.to_bits(), row.next_float.to_bits(), "nextFloat 第 {i} 项");

        let n = r.next_int_bounded(1000);
        assert_eq!(n, row.next_int_1000, "nextInt(1000) 第 {i} 项");

        let b = r.next_boolean();
        assert_eq!(b, row.next_boolean, "nextBoolean 第 {i} 项");

        let g = r.next_gaussian();
        assert_eq!(
            g.to_bits(),
            row.next_gaussian.to_bits(),
            "nextGaussian 第 {i} 项"
        );
    }
}
