//! 栅栏门打开态对拍（PORT-CLIENT-096，L0）。
use mc_client::fence_gate::{DIRECTION_EAST, DIRECTION_NORTH, DIRECTION_SOUTH, DIRECTION_WEST};
use mc_client::fence_gate_open::fence_gate_open_segments;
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
fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}
fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}
fn seg(t: (f32, f32, f32, f32, f32, f32)) -> String {
    format!(
        "{},{},{},{},{},{}",
        bits(t.0),
        bits(t.1),
        bits(t.2),
        bits(t.3),
        bits(t.4),
        bits(t.5)
    )
}

#[test]
fn golden_fence_gate_open_matches_cpp() {
    let json = read_golden("client/fence_gate_open.json");
    let mut checks = 0usize;

    let go = case_lines(&json, "open");
    let dirs = [
        DIRECTION_EAST,
        DIRECTION_WEST,
        DIRECTION_SOUTH,
        DIRECTION_NORTH,
    ];
    for (i, dir) in dirs.iter().enumerate() {
        let segs = fence_gate_open_segments(*dir);
        assert_eq!(segs.len(), 8, "段数应为 8");
        let got = segs.iter().map(|s| seg(*s)).collect::<Vec<_>>().join("|");
        assert_eq!(sfield(go[i], "args"), got, "open {i}");
        checks += 1;
    }

    assert!(checks >= 4, "检查点过少: {checks}");
}
