//! 合成按钮悬停对拍（PORT-CLIENT-050，L0）。
use mc_client::craft_button::craft_button_hovered;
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
fn golden_craft_button_matches_cpp() {
    let json = read_golden("client/craft_button.json");
    let mut checks = 0usize;

    let gh = case_lines(&json, "hover");
    let cases: [(bool, bool, bool, f32, f32); 8] = [
        (true, true, true, 100.0, 50.0),
        (true, true, false, 100.0, 50.0),
        (true, true, true, 20.0, 50.0),
        (true, false, true, 100.0, 50.0),
        (false, true, true, 100.0, 50.0),
        (true, true, true, 100.0, 100.0),
        (true, true, true, 30.0, 50.0),
        (true, true, true, 100.0, 30.0),
    ];
    for (i, (active, touch, down, xm, ym)) in cases.iter().enumerate() {
        let r = craft_button_hovered(*active, *touch, *down, *xm, *ym, 30.0, 30.0, 80.0, 60.0);
        assert_eq!(sfield(gh[i], "args"), (r as i32).to_string(), "hover {i}");
        checks += 1;
    }

    assert!(checks >= 6, "检查点过少: {checks}");
}
