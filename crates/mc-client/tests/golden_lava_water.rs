//! 岩浆遇水对拍（PORT-CLIENT-070，L0）。
use mc_client::lava_water::lava_meets_water;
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
fn golden_lava_water_matches_cpp() {
    let json = read_golden("client/lava_water.json");
    let mut checks = 0usize;

    let gl = case_lines(&json, "lava");
    let cases = [
        (true, true, 0),
        (true, true, 2),
        (true, true, 4),
        (true, true, 5),
        (true, false, 0),
        (false, true, 0),
        (true, true, 8),
    ];
    for (i, (lava, water, data)) in cases.iter().enumerate() {
        let got = lava_meets_water(*lava, *water, *data)
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-1".to_string());
        assert_eq!(sfield(gl[i], "args"), got, "lava {i}");
        checks += 1;
    }

    assert!(checks >= 7, "检查点过少: {checks}");
}
