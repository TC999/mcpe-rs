//! 工具破坏速度对拍（PORT-CLIENT-046，L0）。
use mc_client::tool_speed::{item_destroy_speed, pickaxe_destroy_speed, weapon_destroy_speed};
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

#[test]
fn golden_tool_speed_matches_cpp() {
    let json = read_golden("client/tool_speed.json");
    let mut checks = 0usize;

    let gp = case_lines(&json, "pickaxe");
    let pick_cases: [(&str, f32); 6] = [
        ("metal", 8.0),
        ("stone", 8.0),
        ("wood", 8.0),
        ("plant", 8.0),
        ("metal", 6.0),
        ("wood", 1.5),
    ];
    for (i, (m, s)) in pick_cases.iter().enumerate() {
        assert_eq!(
            sfield(gp[i], "args"),
            bits(pickaxe_destroy_speed(m, *s)),
            "pickaxe {i}"
        );
        checks += 1;
    }

    let gw = case_lines(&json, "weapon");
    let weap_cases: [(&str, f32); 4] = [
        ("plant", 2.0),
        ("metal", 2.0),
        ("plant", 3.5),
        ("stone", 2.0),
    ];
    for (i, (m, s)) in weap_cases.iter().enumerate() {
        assert_eq!(
            sfield(gw[i], "args"),
            bits(weapon_destroy_speed(m, *s)),
            "weapon {i}"
        );
        checks += 1;
    }

    let gb = case_lines(&json, "base");
    assert_eq!(sfield(gb[0], "args"), bits(item_destroy_speed()));
    checks += 1;

    assert!(checks >= 10, "检查点过少: {checks}");
}
