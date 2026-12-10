//! 选中槽对拍（PORT-CLIENT-058，L0）。
use mc_client::selection_slot::{get_selection_size, select_slot};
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
fn golden_selection_slot_matches_cpp() {
    let json = read_golden("client/selection_slot.json");
    let mut checks = 0usize;

    let gs = case_lines(&json, "select");
    for (i, slot) in [0i32, 8, -1, 9, 2, 5].iter().enumerate() {
        let sel = select_slot(3, *slot);
        assert_eq!(sfield(gs[i], "args"), sel.to_string(), "select {i}");
        checks += 1;
    }

    let gz = case_lines(&json, "size");
    assert_eq!(sfield(gz[0], "args"), get_selection_size().to_string());
    checks += 1;

    assert!(checks >= 7, "检查点过少: {checks}");
}
