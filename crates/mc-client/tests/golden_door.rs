//! 门放置对拍（PORT-CLIENT-042，L0）。

use mc_client::door_item::{door_axis, door_data, door_dir, door_use_on, place_door};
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
fn golden_door_matches_cpp() {
    let json = read_golden("client/door.json");
    let mut checks = 0usize;

    let gd = case_lines(&json, "dir");
    for (i, rot) in [0.0f32, 45.0, 90.0, 180.0, 270.0, 360.0].iter().enumerate() {
        assert_eq!(sfield(gd[i], "args"), door_dir(*rot).to_string(), "dir {i}");
        checks += 1;
    }

    let ga = case_lines(&json, "axis");
    for d in 0..4 {
        let (xra, zra) = door_axis(d);
        assert_eq!(
            sfield(ga[d as usize], "args"),
            format!("{xra},{zra}"),
            "axis {d}"
        );
        checks += 1;
    }

    let gf = case_lines(&json, "flip");
    let flips: [(bool, bool, i32, i32); 4] = [
        (true, false, 0, 0),
        (false, true, 2, 1),
        (false, false, 1, 2),
        (true, true, 1, 0),
    ];
    for (i, (dl, dr, sl, sr)) in flips.iter().enumerate() {
        let flip = place_door(0, 0, 0, *sl, *sr, *dl, *dr);
        assert_eq!(sfield(gf[i], "args"), (flip as i32).to_string(), "flip {i}");
        checks += 1;
    }

    let gd2 = case_lines(&json, "data");
    for i in (0..4).enumerate() {
        let i = i.1 as usize;
        let d = i as i32 % 4;
        let flip = i >= 2;
        let (bottom, top) = door_data(d, flip);
        assert_eq!(
            sfield(gd2[i], "args"),
            format!("{bottom},{top}"),
            "data {i}"
        );
        checks += 1;
    }

    let gu = case_lines(&json, "useon");
    let uses: [(i32, bool, bool); 5] = [
        (0, true, true),
        (1, true, true),
        (1, false, true),
        (1, true, false),
        (0, false, false),
    ];
    for i in (0..5).enumerate() {
        let i = i.1 as usize;
        let tile = door_use_on(uses[i].0, uses[i].2, uses[i].1, 0.0);
        assert_eq!(
            sfield(gu[i], "args"),
            tile.map(|v| v.to_string())
                .unwrap_or_else(|| "-1".to_string()),
            "useon {i}"
        );
        checks += 1;
    }

    assert!(checks >= 20, "检查点过少: {checks}");
}
