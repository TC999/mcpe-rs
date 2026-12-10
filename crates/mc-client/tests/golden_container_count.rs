//! 容器计数对拍（PORT-CLIENT-055，L0）。
use mc_client::container_count::{num_empty_slots, num_linked_slots};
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
fn golden_container_count_matches_cpp() {
    let json = read_golden("client/container_count.json");
    let mut checks = 0usize;

    let ge = case_lines(&json, "empty");
    let items: Vec<Option<i32>> = vec![
        None,
        Some(11),
        None,
        Some(13),
        None,
        Some(15),
        None,
        Some(17),
        None,
        Some(19),
    ];
    assert_eq!(
        sfield(ge[0], "args"),
        num_empty_slots(3, &items).to_string(),
        "empty 0"
    );
    let items2: Vec<Option<i32>> = vec![
        Some(1),
        Some(11),
        Some(2),
        Some(13),
        Some(3),
        Some(15),
        Some(4),
        Some(17),
        Some(5),
        Some(19),
    ];
    assert_eq!(
        sfield(ge[1], "args"),
        num_empty_slots(3, &items2).to_string(),
        "empty 1"
    );
    checks += 2;

    let gl = case_lines(&json, "linked");
    assert_eq!(
        sfield(gl[0], "args"),
        num_linked_slots(3).to_string(),
        "linked"
    );
    checks += 1;

    assert!(checks >= 3, "检查点过少: {checks}");
}
