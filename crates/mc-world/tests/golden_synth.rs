//! Synth 噪声 golden 对拍（PORT-WORLD-002，L1 容差 0）。
//!
//! `tests/golden/synth/cases.json` 由 C++ 参考实现（源 `synth/`）生成，
//! 本测试逐值比对 f32 **位模式**，要求完全相等。

use mc_core::random::Random;
use mc_world::synth::{ImprovedNoise, PerlinNoise};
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

/// 解析 `"key": [ "hex", ... ]` 形式的浮点数组。
fn parse_hex_array(json: &str, key: &str) -> Vec<f32> {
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
        let v = t.trim_end_matches(',').trim_matches('"');
        if !v.is_empty() && v.chars().all(|c| c.is_ascii_hexdigit()) {
            out.push(f32_from_hex(v));
        }
    }
    out
}

/// 在指定顶层 section（如 `"perlin": {`）内查找整数字段。
///
/// `improved` 与 `perlin` 都有 `hash` 字段，必须限定作用域。
fn parse_int_field_in_section(json: &str, section: &str, key: &str) -> i64 {
    let start_marker = format!("\"{section}\": {{");
    let start = json
        .find(&start_marker)
        .unwrap_or_else(|| panic!("golden 中找不到 section {section}"));
    let body = &json[start..];
    let needle = format!("\"{key}\": ");
    for line in body.lines().skip(1) {
        let t = line.trim();
        // 顶层 section 结束标记
        if t == "}," || t == "}" {
            break;
        }
        if let Some(rest) = t.strip_prefix(&needle) {
            let v: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '-')
                .collect();
            return v
                .parse()
                .unwrap_or_else(|_| panic!("{section}.{key}: {rest}"));
        }
    }
    panic!("golden 的 section {section} 中找不到字段 {key}")
}

fn parse_hex_field(json: &str, key: &str) -> f32 {
    let needle = format!("\"{key}\": \"");
    for line in json.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix(&needle) {
            let v: String = rest.chars().take_while(|c| *c != '"').collect();
            return f32_from_hex(&v);
        }
    }
    panic!("golden 中找不到字段 {key}")
}

#[test]
fn improved_noise_offsets_and_hash_match_cpp() {
    let json = read_golden("synth/cases.json");
    let mut r = Random::new(12345);
    let n = ImprovedNoise::new(&mut r);

    assert_eq!(n.xo.to_bits(), parse_hex_field(&json, "xo").to_bits(), "xo");
    assert_eq!(n.yo.to_bits(), parse_hex_field(&json, "yo").to_bits(), "yo");
    assert_eq!(n.zo.to_bits(), parse_hex_field(&json, "zo").to_bits(), "zo");

    // hashCode 遍历全部 512 项置换表，等价于锁定整张表
    assert_eq!(
        i64::from(n.hash_code()),
        parse_int_field_in_section(&json, "improved", "hash"),
        "置换表内容与 C++ 不一致"
    );
}

#[test]
fn improved_noise_samples_match_cpp_bit_for_bit() {
    let json = read_golden("synth/cases.json");
    let expected = parse_hex_array(&json, "noise");
    assert_eq!(expected.len(), 1000, "golden 采样点数量");

    let mut r = Random::new(12345);
    let n = ImprovedNoise::new(&mut r);

    for (i, exp) in expected.iter().enumerate() {
        let x = (i % 37) as f32 * 0.7 - 3.1;
        let y = (i % 23) as f32 * 1.3 - 7.7;
        let z = (i % 11) as f32 * 2.9 - 1.9;
        let actual = n.noise(x, y, z);
        assert_eq!(
            actual.to_bits(),
            exp.to_bits(),
            "noise 第 {i} 点不一致（x={x}, y={y}, z={z}）"
        );
    }
}

#[test]
fn perlin_value_2d_matches_cpp() {
    let json = read_golden("synth/cases.json");
    let expected = parse_hex_array(&json, "value_2d");
    assert_eq!(expected.len(), 200);

    let mut r = Random::new(777);
    let pn = PerlinNoise::new(&mut r, 4);

    for (i, exp) in expected.iter().enumerate() {
        let x = i as f32 * 0.37 - 20.0;
        let y = i as f32 * 0.11 - 5.0;
        assert_eq!(
            pn.get_value(x, y).to_bits(),
            exp.to_bits(),
            "getValue 2D 第 {i} 点不一致"
        );
    }
}

#[test]
fn perlin_value_3d_matches_cpp() {
    let json = read_golden("synth/cases.json");
    let expected = parse_hex_array(&json, "value_3d");
    assert_eq!(expected.len(), 200);

    let mut r = Random::new(777);
    let pn = PerlinNoise::new(&mut r, 4);

    for (i, exp) in expected.iter().enumerate() {
        let x = i as f32 * 0.29 - 15.0;
        let y = i as f32 * 0.13 - 3.0;
        let z = i as f32 * 0.41 - 10.0;
        assert_eq!(
            pn.get_value_3d(x, y, z).to_bits(),
            exp.to_bits(),
            "getValue 3D 第 {i} 点不一致"
        );
    }
}

#[test]
fn perlin_region_2d_matches_cpp() {
    let json = read_golden("synth/cases.json");
    let expected = parse_hex_array(&json, "region_2d");
    assert_eq!(expected.len(), 64, "8x8 区域");

    let mut r = Random::new(777);
    let pn = PerlinNoise::new(&mut r, 4);

    let mut region = vec![0.0f32; 8 * 8];
    pn.get_region_2d(&mut region, 0, 0, 8, 8, 1.0, 1.0);

    for (i, exp) in expected.iter().enumerate() {
        assert_eq!(
            region[i].to_bits(),
            exp.to_bits(),
            "getRegion_2d 第 {i} 项不一致（ySize==1 快路径）"
        );
    }
}

#[test]
fn perlin_region_3d_matches_cpp() {
    let json = read_golden("synth/cases.json");
    let expected = parse_hex_array(&json, "region_3d");
    assert_eq!(expected.len(), 64, "4x4x4 区域");

    let mut r = Random::new(777);
    let pn = PerlinNoise::new(&mut r, 4);

    let mut region = vec![0.0f32; 4 * 4 * 4];
    pn.get_region(&mut region, 0.0, 0.0, 0.0, 4, 4, 4, 1.0, 1.0, 1.0);

    for (i, exp) in expected.iter().enumerate() {
        assert_eq!(
            region[i].to_bits(),
            exp.to_bits(),
            "getRegion 3D 第 {i} 项不一致（通用分支）"
        );
    }
}

#[test]
fn perlin_hash_matches_cpp() {
    let json = read_golden("synth/cases.json");
    let mut r = Random::new(777);
    let pn = PerlinNoise::new(&mut r, 4);
    assert_eq!(
        i64::from(pn.hash_code()),
        parse_int_field_in_section(&json, "perlin", "hash")
    );
}
