//! Tile 属性表 golden 对拍（PORT-WORLD-007，L1）。
//!
//! `tests/golden/tile/cases.json` 与 `crates/mc-world/src/tile_table.rs` **同源生成**
//! （`tools/golden/extract_tiles.py`）。
//!
//! **局限（重要）**：两侧都来自同一份文本提取，不是「Rust 独立实现 vs C++ 参考实现」。
//! 提取器的可靠性由两类证据支撑：
//!
//! 1. 锚点断言（extract_tiles.py 内的 assert，针对源码中可直接读到的事实）
//! 2. 源 setter 语义的显式建模（`setExplodeable(x)` → x*3；`setDestroyTime` 联动）
//!
//! 待 Tile 子类可独立编译后，应改为直接链接源实现导出。已登记 OPEN-Q-2。

use mc_world::tile_table::{tile, TILES};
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

#[derive(Debug)]
struct Entry {
    id: u8,
    destroy_speed: f32,
    explode: f32,
    light_block: Option<i32>,
    light_emission: i32,
}

fn parse_entries(json: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    for line in json.lines() {
        let t = line.trim().trim_end_matches(',');
        let Some(rest) = t.strip_prefix("{\"destroySpeed\": ") else {
            continue;
        };
        let mut e = Entry {
            id: 0,
            destroy_speed: 0.0,
            explode: 0.0,
            light_block: None,
            light_emission: 0,
        };
        // 首个值是 destroySpeed
        let first_end = rest.find(',').expect("destroySpeed 后的逗号");
        e.destroy_speed = rest[..first_end].trim().parse().expect("destroySpeed");
        let mut idx = first_end + 1;
        while idx < rest.len() {
            let Some(q) = rest[idx..].find('"') else {
                break;
            };
            let ks = idx + q + 1;
            let Some(q2) = rest[ks..].find('"') else {
                break;
            };
            let key = &rest[ks..ks + q2];
            let after = ks + q2 + 1;
            let Some(colon) = rest[after..].find(':') else {
                break;
            };
            let vs = after + colon + 1;
            let ve = rest[vs..]
                .find([',', '}'])
                .map(|x| vs + x)
                .unwrap_or(rest.len());
            let v = rest[vs..ve].trim();
            match key {
                "explode" => e.explode = v.parse().expect("explode"),
                "id" => e.id = v.parse().expect("id"),
                "lightBlock" => {
                    e.light_block = if v == "null" {
                        None
                    } else {
                        Some(v.parse().expect("lb"))
                    }
                }
                "lightEmission" => e.light_emission = v.parse().expect("le"),
                _ => {}
            }
            idx = ve + 1;
        }
        out.push(e);
    }
    out
}

#[test]
fn tile_table_matches_golden() {
    let json = read_golden("tile/cases.json");
    let entries = parse_entries(&json);
    assert_eq!(entries.len(), TILES.len(), "方块数量不一致");

    for (i, e) in entries.iter().enumerate() {
        let t = TILES[i];
        assert_eq!(t.0, e.id, "第 {i} 项的 id 不一致");
        assert_eq!(t.2, e.destroy_speed, "方块 {} 的 destroySpeed", e.id);
        assert_eq!(t.3, e.explode, "方块 {} 的 explosionResistance", e.id);
        let actual_lb = if t.4 == -1 { None } else { Some(t.4) };
        assert_eq!(actual_lb, e.light_block, "方块 {} 的 lightBlock", e.id);
        assert_eq!(t.5, e.light_emission, "方块 {} 的 lightEmission", e.id);
    }
}

#[test]
fn anchors_from_source_hold() {
    // 可直接从 Tile.cpp 源码读到的事实
    assert_eq!(
        tile(7).expect("bedrock").destroy_speed,
        -1.0,
        "Tile.cpp:167"
    );
    assert_eq!(tile(8).expect("water").light_block, 3, "Tile.cpp:168");
    assert_eq!(tile(79).expect("ice").light_block, 3, "Tile.cpp:227");
    assert_eq!(tile(1).expect("rock").destroy_speed, 1.5, "Tile.cpp:161");
    // setExplodeable(10) 存的是 10*3 = 30（Tile.cpp:683）
    assert_eq!(
        tile(1).expect("rock").explosion_resistance,
        30.0,
        "Tile.cpp:683"
    );
    // bedrock: setDestroyTime(-1) 后 setExplodeable(6000000) → 6000000*3
    assert_eq!(
        tile(7).expect("bedrock").explosion_resistance,
        18_000_000.0,
        "Tile.cpp:167 + 683"
    );
    // torch: setLightEmission(15/16.0f) → (int)(15 * 15/16) = 14
    assert_eq!(tile(50).expect("torch").light_emission, 14, "Tile.cpp:202");
    // lightGem: setLightEmission(1.0f) → 15
    assert_eq!(
        tile(89).expect("lightGem").light_emission,
        15,
        "Tile.cpp:238"
    );
}

#[test]
fn stairs_without_destroy_time_default_to_zero() {
    // 源中楼梯（StairTile）未调用 setDestroyTime，故 destroySpeed 为默认值
    for id in [53u8, 67, 108, 109, 114, 128, 156] {
        let t = tile(id).unwrap_or_else(|| panic!("id {id} 应存在"));
        assert_eq!(t.destroy_speed, 0.0, "id {id} 的 destroySpeed 应为默认 0");
    }
}

#[test]
fn unused_ids_are_absent() {
    for id in [0u8, 19, 23, 25, 27, 28, 29, 32, 33, 34, 36, 52, 55] {
        assert!(tile(id).is_none(), "id {id} 不应存在");
    }
}

#[test]
fn table_is_sorted_and_unique() {
    for w in TILES.windows(2) {
        assert!(w[0].0 < w[1].0, "TILES 必须按 id 严格升序");
    }
}
