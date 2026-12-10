//! 楼梯台阶形状对拍（PORT-CLIENT-086，L0）。
use mc_client::stairs_shape::{stairs_step_shape, StepShape};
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

fn fmt(s: &StepShape) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}:{}",
        bits(s.west),
        bits(s.bottom),
        bits(s.north),
        bits(s.east),
        bits(s.top),
        bits(s.south),
        bits(s.check_inner_piece as i32 as f32)
    )
}

#[test]
fn golden_stairs_shape_matches_cpp() {
    let json = read_golden("client/stairs_shape.json");
    let mut checks = 0usize;

    let gs = case_lines(&json, "stairs");
    let cases = [
        (0i32, false, 0i32, false, false),
        (1, false, 0, false, false),
        (2, false, 0, false, false),
        (3, false, 0, false, false),
        (0, true, 3, false, false),
        (0, true, 3, true, false),
        (2, true, 1, false, false),
        (3, true, 0, false, false),
        (4, false, 0, false, false),
        (0, true, 2, false, false),
        (0, true, 2, false, true),
    ];
    for (i, (data, bs, bd, lf, lb)) in cases.iter().enumerate() {
        let s = stairs_step_shape(*data, *bs, *bd, *lf, *lb);
        assert_eq!(sfield(gs[i], "args"), fmt(&s), "stairs {i}");
        checks += 1;
    }

    assert!(checks >= 9, "检查点过少: {checks}");
}
