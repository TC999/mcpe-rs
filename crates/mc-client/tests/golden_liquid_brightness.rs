//! 液体亮度对拍（PORT-CLIENT-072，L0）。
use mc_client::liquid_brightness::liquid_brightness;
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
fn golden_liquid_brightness_matches_cpp() {
    let json = read_golden("client/liquid_brightness.json");
    let mut checks = 0usize;

    let gb = case_lines(&json, "bright");
    let pairs = [(0.2f32, 0.8f32), (0.9, 0.1), (0.5, 0.5), (0.0, 1.0)];
    for (i, (a, b)) in pairs.iter().enumerate() {
        assert_eq!(
            sfield(gb[i], "args"),
            bits(liquid_brightness(*a, *b)),
            "bright {i}"
        );
        checks += 1;
    }

    assert!(checks >= 4, "检查点过少: {checks}");
}
