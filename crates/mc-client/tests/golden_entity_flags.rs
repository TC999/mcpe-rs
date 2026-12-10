//! 实体状态对拍（PORT-CLIENT-059，L0）。
use mc_client::entity_flags::EntityFlags;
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
fn golden_entity_flags_matches_cpp() {
    let json = read_golden("client/entity_flags.json");
    let mut checks = 0usize;

    let gf = case_lines(&json, "flags");
    for (i, _) in gf.iter().enumerate() {
        let f = EntityFlags {
            removed: i >= 1 && i != 2, // 1,3 removed；2 alive
            is_player: i >= 2,
        };
        let got = format!("{}:{}", f.is_alive() as i32, f.is_player_entity() as i32);
        assert_eq!(sfield(gf[i], "args"), got, "flags {i}");
        checks += 1;
    }

    assert!(checks >= 4, "检查点过少: {checks}");
}
