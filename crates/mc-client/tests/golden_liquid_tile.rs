//! 液体方块对拍（PORT-CLIENT-062，L0）。
use mc_client::liquid_tile::{liquid_may_pick, liquid_resource, liquid_tick_delay};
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
fn golden_liquid_tile_matches_cpp() {
    let json = read_golden("client/liquid_tile.json");
    let mut checks = 0usize;

    let gm = case_lines(&json, "maypick");
    for (i, _) in gm.iter().enumerate() {
        let liquid = i % 2 == 0;
        let data = if i < 2 { 0 } else { 1 };
        let got = liquid_may_pick(liquid, data);
        assert_eq!(
            sfield(gm[i], "args"),
            (got as i32).to_string(),
            "maypick {i}"
        );
        checks += 1;
    }

    let gt = case_lines(&json, "tick");
    for i in 0..3 {
        let got = liquid_tick_delay([0, 1, 2][i]);
        assert_eq!(sfield(gt[i], "args"), got.to_string(), "tick {i}");
        checks += 1;
    }

    let gr = case_lines(&json, "resource");
    assert_eq!(
        sfield(gr[0], "args"),
        liquid_resource(0, 0).to_string(),
        "resource"
    );
    checks += 1;

    assert!(checks >= 8, "检查点过少: {checks}");
}
