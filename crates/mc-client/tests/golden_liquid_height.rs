//! 液体高度对拍（PORT-CLIENT-067，L0）。
use mc_client::liquid_height::liquid_height;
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
fn golden_liquid_height_matches_cpp() {
    let json = read_golden("client/liquid_height.json");
    let mut checks = 0usize;

    let gh = case_lines(&json, "height");
    for (i, d) in [0i32, 1, 4, 7, 8, 15].iter().enumerate() {
        assert_eq!(sfield(gh[i], "args"), bits(liquid_height(*d)), "height {i}");
        checks += 1;
    }

    assert!(checks >= 6, "检查点过少: {checks}");
}
