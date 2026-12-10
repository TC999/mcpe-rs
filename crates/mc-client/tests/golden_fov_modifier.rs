//! FOV 修改器对拍（PORT-CLIENT-047，L0）。
use mc_client::fov_modifier::{fov_modifier, DEFAULT_WALK_SPEED, MAX_DRAW_DURATION};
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
fn golden_fov_modifier_matches_cpp() {
    let json = read_golden("client/fov_modifier.json");
    let mut checks = 0usize;

    let gf = case_lines(&json, "fov");
    let cases: [(bool, f32, f32, bool, i32); 6] = [
        (false, 0.1, 1.0, false, 0),
        (true, 0.1, 1.0, false, 0),
        (false, 0.2, 1.0, false, 0),
        (false, 0.1, 2.0, false, 0),
        (false, 0.1, 1.0, true, 10),
        (false, 0.1, 1.0, true, 30),
    ];
    for (i, (flying, ws, wm, bow, ticks)) in cases.iter().enumerate() {
        let v = fov_modifier(*flying, *ws, *wm, *bow, *ticks);
        assert_eq!(sfield(gf[i], "args"), bits(v), "fov {i}");
        checks += 1;
    }

    assert_eq!(DEFAULT_WALK_SPEED, 0.1);
    assert_eq!(MAX_DRAW_DURATION, 20);
    checks += 2;

    assert!(checks >= 8, "检查点过少: {checks}");
}
