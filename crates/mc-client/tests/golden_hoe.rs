//! 锄头耕地对拍（PORT-CLIENT-043，L0）。
use mc_client::hoe_item::hoe_use_on;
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
fn golden_hoe_matches_cpp() {
    let json = read_golden("client/hoe.json");
    let mut checks = 0usize;

    let gh = case_lines(&json, "hoe");
    let cases: [(i32, i32, i32, bool, bool); 7] = [
        (0, 0, 2, false, false),
        (0, 0, 3, false, true),
        (0, 0, 2, false, true),
        (1, 0, 2, false, false),
        (0, 1, 2, false, false),
        (0, 0, 1, false, false),
        (0, 0, 2, true, true),
    ];
    for i in 0..7 {
        let (ok, seed) = hoe_use_on(cases[i].0, cases[i].1, cases[i].2, cases[i].3, cases[i].4);
        assert_eq!(
            sfield(gh[i], "args"),
            format!("{}:{}", ok as i32, seed as i32),
            "hoe {i}"
        );
        checks += 1;
    }

    assert!(checks >= 7, "检查点过少: {checks}");
}
