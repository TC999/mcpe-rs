//! 堆叠判定对拍（PORT-CLIENT-045，L0）。
use mc_client::stackable::{is_stackable, ItemStackData};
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

fn mk(
    id: i32,
    count: i32,
    aux: i32,
    max_stack: i32,
    max_damage: i32,
    damage: i32,
    stacked_by_data: bool,
) -> ItemStackData {
    ItemStackData {
        id,
        count,
        aux,
        max_stack,
        max_damage,
        damage,
        stacked_by_data,
    }
}

#[test]
fn golden_stackable_matches_cpp() {
    let json = read_golden("client/stackable.json");
    let mut checks = 0usize;

    let gi = case_lines(&json, "inst");
    let inst: [(i32, bool, bool); 6] = [
        (64, false, false),
        (1, false, false),
        (64, true, true),
        (64, true, false),
        (64, false, true),
        (0, false, false),
    ];
    for (i, (max_stack, damagable, damaged)) in inst.iter().enumerate() {
        let d = mk(
            10,
            1,
            0,
            *max_stack,
            if *damagable { 100 } else { 0 },
            if *damaged { 1 } else { 0 },
            false,
        );
        assert_eq!(
            sfield(gi[i], "args"),
            (d.instance_is_stackable() as i32).to_string(),
            "inst {i}"
        );
        checks += 1;
    }

    let gs = case_lines(&json, "static");
    let a = mk(10, 1, 0, 64, 0, 0, false);
    let cases: [(i32, i32, i32, i32, bool, bool, bool); 6] = [
        (10, 0, 64, 0, false, false, false),
        (11, 0, 64, 0, false, false, false),
        (10, 1, 64, 0, false, false, true),
        (10, 1, 64, 0, false, false, false),
        (10, 0, 64, 1, true, true, false),
        (10, 0, 64, 0, false, false, false),
    ];
    for (i, (b_id, b_aux, b_max_stack, _b_dmg, b_damagable, b_damaged, b_stacked)) in
        cases.iter().enumerate()
    {
        let b = mk(
            *b_id,
            1,
            *b_aux,
            *b_max_stack,
            if *b_damagable { 100 } else { 0 },
            if *b_damaged { 1 } else { 0 },
            *b_stacked,
        );
        let a_opt = if i == 5 { None } else { Some(&a) };
        assert_eq!(
            sfield(gs[i], "args"),
            (is_stackable(a_opt, Some(&b)) as i32).to_string(),
            "static {i}"
        );
        checks += 1;
    }

    assert!(checks >= 11, "检查点过少: {checks}");
}
