//! 楼梯内角对拍（PORT-CLIENT-089，L0）。
use mc_client::stairs_inner::{stairs_inner_shape, InnerShape};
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
fn fmt(s: &InnerShape) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}:{}",
        bits(s.west),
        bits(s.bottom),
        bits(s.north),
        bits(s.east),
        bits(s.top),
        bits(s.south),
        bits(s.has_inner as i32 as f32)
    )
}

#[test]
fn golden_stairs_inner_matches_cpp() {
    let json = read_golden("client/stairs_inner.json");
    let mut checks = 0usize;

    let g = case_lines(&json, "inner");
    let cases = [
        (0i32, false, 0i32, false, false),
        (0, true, 3, false, false),
        (0, true, 2, false, false),
        (1, true, 3, false, false),
        (2, true, 1, false, false),
        (2, true, 0, false, false),
        (3, true, 1, false, false),
        (3, true, 0, false, false),
        (4, true, 3, false, false),
        (0, true, 3, true, false),
    ];
    for (i, (data, fs, fd, lf, lb)) in cases.iter().enumerate() {
        let s = stairs_inner_shape(*data, *fs, *fd, *lf, *lb);
        assert_eq!(sfield(g[i], "args"), fmt(&s), "inner {i}");
        checks += 1;
    }

    assert!(checks >= 10, "检查点过少: {checks}");
}
