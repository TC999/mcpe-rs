//! 栅栏门对拍（PORT-CLIENT-088，L0）。
use mc_client::fence_gate::{
    fence_gate_aabb, fence_gate_use, get_direction, is_open, player_direction,
};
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

#[test]
fn golden_fence_gate_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("client/fence_gate.json");
    let mut checks = 0usize;

    let gs = case_lines(&json, "state");
    for (i, data) in [0i32, 1, 2, 3, 4, 7].iter().enumerate() {
        let got = format!("{}:{}", is_open(*data) as i32, get_direction(*data));
        assert_eq!(sfield(gs[i], "args"), got, "state {i}");
        checks += 1;
    }

    let ga = case_lines(&json, "aabb");
    for (i, data) in [0i32, 1, 2, 4].iter().enumerate() {
        let got = match fence_gate_aabb(*data) {
            None => "none".to_string(),
            Some(t) => format!(
                "{}:{}:{}:{}:{}:{}",
                bits(t.0),
                bits(t.1),
                bits(t.2),
                bits(t.3),
                bits(t.4),
                bits(t.5)
            ),
        };
        assert_eq!(sfield(ga[i], "args"), got, "aabb {i}");
        checks += 1;
    }

    let gp = case_lines(&json, "pdir");
    for (i, rot) in [0.0f32, 90.0, 180.0, 270.0, 45.0].iter().enumerate() {
        assert_eq!(
            sfield(gp[i], "args"),
            player_direction(*rot).to_string(),
            "pdir {i}"
        );
        checks += 1;
    }

    let gu = case_lines(&json, "use");
    let cases = [(0i32, 180.0f32), (2, 0.0), (6, 0.0), (1, 90.0)];
    for (i, (data, rot)) in cases.iter().enumerate() {
        assert_eq!(
            sfield(gu[i], "args"),
            fence_gate_use(*data, *rot).to_string(),
            "use {i}"
        );
        checks += 1;
    }

    assert!(checks >= 19, "检查点过少: {checks}");
}
