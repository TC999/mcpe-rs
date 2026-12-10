//! 背包攻击/破坏对拍（PORT-CLIENT-116，L0）。
use mc_client::inventory_tool::{
    inventory_attack_damage, inventory_can_destroy, inventory_destroy_speed, SelectedItem,
};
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
fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}
fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}
fn item(id: i32, atk: i32, special: bool, speed: f32) -> SelectedItem {
    SelectedItem {
        id,
        attack_damage: atk,
        can_destroy_special: special,
        destroy_speed: speed,
    }
}

#[test]
fn golden_inventory_tool_matches_cpp() {
    let json = read_golden("client/inventory_tool.json");
    let mut checks = 0usize;

    let ga = case_lines(&json, "atk");
    let with_item = item(300, 5, false, 1.0);
    assert_eq!(
        sfield(ga[0], "args"),
        inventory_attack_damage(Some(&with_item)).to_string(),
        "atk 0"
    );
    assert_eq!(
        sfield(ga[1], "args"),
        inventory_attack_damage(None).to_string(),
        "atk 1"
    );
    checks += 2;

    let gd = case_lines(&json, "destroy");
    let cases = [
        (Some(item(300, 1, true, 1.0)), false),
        (Some(item(300, 1, false, 1.0)), false),
        (None, true),
        (None, false),
    ];
    for (i, (it, always)) in cases.iter().enumerate() {
        assert_eq!(
            sfield(gd[i], "args"),
            (inventory_can_destroy(it.as_ref(), *always) as i32).to_string(),
            "destroy {i}"
        );
        checks += 1;
    }

    let gs = case_lines(&json, "speed");
    let scases = [
        (Some(item(300, 1, false, 8.0)),),
        (Some(item(255, 1, false, 8.0)),),
        (Some(item(256, 1, false, 8.0)),),
        (None,),
    ];
    for (i, (it,)) in scases.iter().enumerate() {
        assert_eq!(
            sfield(gs[i], "args"),
            bits(inventory_destroy_speed(it.as_ref())),
            "speed {i}"
        );
        checks += 1;
    }

    assert!(checks >= 10, "检查点过少: {checks}");
}
