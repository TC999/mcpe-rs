//! Biome 分类 golden 对拍（PORT-WORLD-003，L1）。
//!
//! `tests/golden/biome/cases.json` 由 C++ 侧逐行复刻的决策树生成
//! （`Biome.cpp` 无法单独链接，见任务卡 §7 说明）。

use mc_world::biome::{classify, get_biome, BiomeKind, BIOME_MAP, MAP_SIZE};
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

/// 从 `"cells": [ ... ]` 中取出 64 行 hex 字符串。
fn parse_cells(json: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_section = false;
    for line in json.lines() {
        let t = line.trim();
        if t.starts_with("\"cells\"") {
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
        if !v.is_empty() {
            out.push(v.to_string());
        }
    }
    out
}

fn kind_from_digit(c: char) -> BiomeKind {
    match c {
        '0' => BiomeKind::RainForest,
        '1' => BiomeKind::Swampland,
        '2' => BiomeKind::SeasonalForest,
        '3' => BiomeKind::Forest,
        '4' => BiomeKind::Savanna,
        '5' => BiomeKind::Shrubland,
        '6' => BiomeKind::Taiga,
        '7' => BiomeKind::Desert,
        '8' => BiomeKind::Plains,
        '9' => BiomeKind::IceDesert,
        'a' => BiomeKind::Tundra,
        other => panic!("未知的 biome 编码字符: {other}"),
    }
}

#[test]
fn biome_lookup_table_matches_cpp() {
    let json = read_golden("biome/cases.json");
    let cells = parse_cells(&json);
    assert_eq!(cells.len(), 64, "查找表应有 64 行");

    let mut checked = 0;
    for (b, row) in cells.iter().enumerate() {
        assert_eq!(row.chars().count(), 64, "第 {b} 行应有 64 列");
        for (a, ch) in row.chars().enumerate() {
            let expected = kind_from_digit(ch);
            let actual = BIOME_MAP[a + b * MAP_SIZE];
            assert_eq!(
                actual,
                expected,
                "查找表 [{a}, {b}] 不一致（a/63={}, b/63={}）",
                a as f32 / 63.0,
                b as f32 / 63.0
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 64 * 64, "应校验 4096 项");
}

#[test]
fn classify_branches_match_cpp() {
    let json = read_golden("biome/cases.json");

    let mut checked = 0;
    for line in json.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("{\"d\": \"") else {
            continue;
        };
        let (d_hex, rest) = rest.split_once("\", \"k\": ").expect("d/k split");
        let (k_s, rest) = rest.split_once(", \"t\": \"").expect("k/t split");
        let t_hex = rest.trim_end_matches(['"', '}', ','].as_ref());

        let d = f32_from_hex(d_hex);
        let temp = f32_from_hex(t_hex);
        let expected = match k_s.trim().parse::<usize>().expect("k") {
            0 => BiomeKind::RainForest,
            1 => BiomeKind::Swampland,
            2 => BiomeKind::SeasonalForest,
            3 => BiomeKind::Forest,
            4 => BiomeKind::Savanna,
            5 => BiomeKind::Shrubland,
            6 => BiomeKind::Taiga,
            7 => BiomeKind::Desert,
            8 => BiomeKind::Plains,
            9 => BiomeKind::IceDesert,
            10 => BiomeKind::Tundra,
            n => panic!("未知 biome 编号 {n}"),
        };

        assert_eq!(classify(temp, d), expected, "classify({temp}, {d}) 不一致");
        checked += 1;
    }
    assert!(checked >= 10, "分支用例过少: {checked}");
}

#[test]
fn get_biome_lookup_matches_table() {
    // 源 getBiome 走 map[(int)(t*63) + (int)(d*63)*64]
    for i in 0..=63 {
        let t = i as f32 / 63.0;
        let d = (63 - i) as f32 / 63.0;
        let a = (t * 63.0) as usize;
        let b = (d * 63.0) as usize;
        assert_eq!(get_biome(t, d), BIOME_MAP[a + b * MAP_SIZE]);
    }
}
