//! 液体深度对拍（PORT-CLIENT-066，L0）。
use mc_client::liquid_depth::{liquid_depth, liquid_rendered_depth};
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
fn golden_liquid_depth_matches_cpp() {
    let json = read_golden("client/liquid_depth.json");
    let mut checks = 0usize;

    let gd = case_lines(&json, "depth");
    let cases = [
        (true, 0),
        (true, 3),
        (true, 8),
        (true, 15),
        (false, 0),
        (false, 8),
    ];
    for (i, (m, data)) in cases.iter().enumerate() {
        let got = format!(
            "{}:{}",
            liquid_depth(*m, *data),
            liquid_rendered_depth(*m, *data)
        );
        assert_eq!(sfield(gd[i], "args"), got, "depth {i}");
        checks += 1;
    }

    assert!(checks >= 6, "检查点过少: {checks}");
}
