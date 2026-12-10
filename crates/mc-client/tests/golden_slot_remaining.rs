//! 剩余空间匹配对拍（PORT-CLIENT-056，L0）。
use mc_client::slot_remaining::{slot_with_remaining_space, SlotItem};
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

fn slot(
    id: i32,
    count: i32,
    max_stack: i32,
    aux: i32,
    is_stackable: bool,
    stacked_by_data: bool,
) -> SlotItem {
    SlotItem {
        id,
        count,
        max_stack,
        aux,
        is_stackable,
        stacked_by_data,
    }
}

#[test]
fn golden_slot_remaining_matches_cpp() {
    let json = read_golden("client/slot_remaining.json");
    let mut checks = 0usize;

    let gs = case_lines(&json, "slot");
    let items = vec![
        Some(slot(10, 5, 64, 0, true, false)),
        Some(slot(11, 5, 64, 0, true, false)),
        Some(slot(10, 64, 64, 0, true, false)),
        Some(slot(10, 5, 64, 0, false, false)),
        Some(slot(10, 5, 64, 1, true, true)),
    ];
    let target = slot(10, 1, 64, 0, true, false);
    assert_eq!(
        sfield(gs[0], "args"),
        slot_with_remaining_space(&items, &target, 64).to_string(),
        "slot"
    );
    checks += 1;

    let g2 = case_lines(&json, "slot2");
    let items2 = vec![
        None,
        Some(slot(10, 64, 64, 0, true, false)),
        Some(slot(10, 3, 64, 0, true, false)),
        Some(slot(11, 5, 64, 0, true, false)),
        Some(slot(10, 5, 64, 2, true, true)),
        Some(slot(10, 5, 64, 0, true, false)),
        Some(slot(10, 5, 64, 0, true, false)),
    ];
    assert_eq!(
        sfield(g2[0], "args"),
        slot_with_remaining_space(&items2, &target, 64).to_string(),
        "slot2"
    );
    checks += 1;

    let g3 = case_lines(&json, "slot3");
    let items3 = vec![
        Some(slot(11, 5, 64, 0, true, false)),
        Some(slot(12, 5, 64, 0, true, false)),
        Some(slot(13, 5, 64, 0, true, false)),
    ];
    assert_eq!(
        sfield(g3[0], "args"),
        slot_with_remaining_space(&items3, &target, 64).to_string(),
        "slot3"
    );
    checks += 1;

    let g4 = case_lines(&json, "slot4");
    let items4 = vec![
        Some(slot(10, 64, 64, 0, true, false)),
        Some(slot(10, 64, 128, 0, true, false)),
        Some(slot(10, 30, 30, 0, true, false)),
        Some(slot(10, 5, 64, 0, true, false)),
    ];
    assert_eq!(
        sfield(g4[0], "args"),
        slot_with_remaining_space(&items4, &target, 64).to_string(),
        "slot4"
    );
    checks += 1;

    let g5 = case_lines(&json, "slot5");
    let items5 = vec![
        Some(slot(10, 64, 128, 0, true, false)),
        Some(slot(10, 5, 64, 0, true, false)),
    ];
    assert_eq!(
        sfield(g5[0], "args"),
        slot_with_remaining_space(&items5, &target, 64).to_string(),
        "slot5"
    );
    checks += 1;

    let g6 = case_lines(&json, "slot6");
    let items6 = vec![
        Some(slot(10, 5, 64, 1, true, true)),
        Some(slot(10, 5, 64, 0, true, true)),
    ];
    assert_eq!(
        sfield(g6[0], "args"),
        slot_with_remaining_space(&items6, &target, 64).to_string(),
        "slot6"
    );
    checks += 1;

    assert!(checks >= 6, "检查点过少: {checks}");
}
