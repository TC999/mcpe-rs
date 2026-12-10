//! 弓/空手变换对拍（PORT-CLIENT-076，L0）。
use mc_client::hand_bow::{bow_aim, empty_hand_transform, MAX_DRAW_DURATION};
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
fn golden_hand_bow_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("client/hand_bow.json");
    let mut checks = 0usize;

    let gb = case_lines(&json, "bow");
    let b = bow_aim(20.0, 10.0, 0.5);
    let got = format!(
        "{}:{}:{}:{}:{}",
        bits(b.time_held),
        bits(b.pow),
        bits(b.jitter_y),
        bits(b.translate_z),
        bits(b.scale_y)
    );
    assert_eq!(sfield(gb[0], "args"), got, "bow 0");

    let b2 = bow_aim(20.0, 20.0, 0.0);
    assert_eq!(sfield(gb[1], "args"), bits(b2.pow), "bow 1");

    let b3 = bow_aim(60.0, 0.0, 0.0);
    assert_eq!(sfield(gb[2], "args"), bits(b3.pow), "bow 2");

    let b4 = bow_aim(5.0, 0.0, 0.0);
    assert_eq!(
        sfield(gb[3], "args"),
        format!("{}:{}", bits(b4.pow), bits(b4.jitter_y)),
        "bow 3"
    );
    checks += 4;

    let ge = case_lines(&json, "empty");
    let e = empty_hand_transform(0.25, 0.5);
    let got = format!(
        "{}:{}:{}|{}:{}:{}|{}:{}:{}",
        bits(e.swing_translate.0),
        bits(e.swing_translate.1),
        bits(e.swing_translate.2),
        bits(e.fixed_translate.0),
        bits(e.fixed_translate.1),
        bits(e.fixed_translate.2),
        bits(e.rotations[0]),
        bits(e.rotations[1]),
        bits(e.rotations[2])
    );
    assert_eq!(sfield(ge[0], "args"), got, "empty");
    checks += 1;

    assert_eq!(MAX_DRAW_DURATION, 20.0);
    checks += 1;

    assert!(checks >= 4, "检查点过少: {checks}");
}
