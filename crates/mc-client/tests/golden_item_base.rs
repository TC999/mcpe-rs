//! 物品基类对拍（PORT-CLIENT-063，L0）。
use mc_client::item_base::ItemBase;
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
fn golden_item_base_matches_cpp() {
    let json = read_golden("client/item_base.json");
    let mut checks = 0usize;

    let gb = case_lines(&json, "base");
    for i in 0..3 {
        let b = ItemBase {
            attack_damage: [1, 5, 2][i],
            can_destroy_special: i == 1,
        };
        let got = format!(
            "{}:{}",
            b.get_attack_damage(),
            b.can_destroy_special() as i32
        );
        assert_eq!(sfield(gb[i], "args"), got, "base {i}");
        checks += 1;
    }

    assert!(checks >= 3, "检查点过少: {checks}");
}
