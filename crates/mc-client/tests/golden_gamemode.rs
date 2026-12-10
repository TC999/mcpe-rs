//! 方块交互对拍（PORT-CLIENT-041，L0）。
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_gamemode_cases()）。

use mc_client::gamemode_logic::{destroy_block, start_destroy_block, use_item_on, TileView};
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
fn sfield<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": \"");
    let start = line.find(&pat).unwrap_or_else(|| panic!("缺少字段 {key}")) + pat.len();
    let rest = &line[start..];
    let end = rest.find('"').expect("字段无终止引号");
    &rest[..end]
}
fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

#[test]
fn golden_gamemode_matches_cpp() {
    let json = read_golden("client/gamemode.json");
    let mut checks = 0usize;

    let gs = case_lines(&json, "start");
    for (i, carried) in [1i32, 517, 0, 5].iter().enumerate() {
        assert_eq!(
            sfield(gs[i], "args"),
            (start_destroy_block(*carried) as i32).to_string(),
            "start {i}"
        );
        checks += 1;
    }

    let gd = case_lines(&json, "destroy");
    let tiles: [Option<TileView>; 6] = [
        None,
        Some(TileView {
            id: 18,
            material: 0,
            on_use: false,
        }),
        Some(TileView {
            id: 1,
            material: 3,
            on_use: false,
        }),
        Some(TileView {
            id: 1,
            material: 0,
            on_use: false,
        }),
        Some(TileView {
            id: 1,
            material: 0,
            on_use: false,
        }),
        Some(TileView {
            id: 1,
            material: 0,
            on_use: false,
        }),
    ];
    let immutables = [false, true, true, true, false, false];
    let set_oks = [true, true, true, true, true, false];
    for i in 0..6 {
        let r = destroy_block(tiles[i], immutables[i], set_oks[i]);
        assert_eq!(sfield(gd[i], "args"), (r as i32).to_string(), "destroy {i}");
        checks += 1;
    }

    let gu = case_lines(&json, "use");
    let cases: [(i32, Option<bool>, bool, bool, bool); 6] = [
        (8, None, false, false, true),
        (1, Some(true), false, false, false),
        (1, Some(false), true, false, false),
        (0, None, false, false, true),
        (1, None, false, true, false),
        (1, None, false, true, true),
    ];
    for i in 0..6 {
        let r = use_item_on(cases[i].0, cases[i].1, cases[i].2, cases[i].3, cases[i].4);
        assert_eq!(sfield(gu[i], "args"), (r as i32).to_string(), "use {i}");
        checks += 1;
    }

    assert!(checks >= 15, "检查点过少: {checks}");
}
