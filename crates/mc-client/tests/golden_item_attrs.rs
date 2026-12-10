//! 物品基础属性对拍（PORT-CLIENT-048，L0）。
use mc_client::item_attrs::ItemAttrs;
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
fn golden_item_attrs_matches_cpp() {
    let json = read_golden("client/item_attrs.json");
    let mut checks = 0usize;

    let ga = case_lines(&json, "attrs");
    let cases: [(i32, bool); 5] = [
        (100, false),
        (100, true),
        (0, false),
        (0, true),
        (10, false),
    ];
    for (i, (md, sbd)) in cases.iter().enumerate() {
        let a = ItemAttrs {
            max_damage: *md,
            stacked_by_data: *sbd,
        };
        assert_eq!(
            sfield(ga[i], "args"),
            format!(
                "{}:{}",
                a.can_be_depleted() as i32,
                a.is_damageable() as i32
            ),
            "attrs {i}"
        );
        checks += 1;
    }

    assert!(checks >= 5, "检查点过少: {checks}");
}
