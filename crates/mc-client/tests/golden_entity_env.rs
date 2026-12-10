//! 实体液体对拍（PORT-CLIENT-064，L0）。
use mc_client::entity_env::EntityEnv;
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
fn golden_entity_env_matches_cpp() {
    let json = read_golden("client/entity_env.json");
    let mut checks = 0usize;

    let ge = case_lines(&json, "env");
    for (i, _) in ge.iter().enumerate() {
        let e = EntityEnv {
            in_water: i < 2,
            contains_material: i % 2 == 0,
        };
        let got = format!("{}:{}", e.is_in_water() as i32, e.is_under_liquid() as i32);
        assert_eq!(sfield(ge[i], "args"), got, "env {i}");
        checks += 1;
    }

    assert!(checks >= 4, "检查点过少: {checks}");
}
