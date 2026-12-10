//! 矿石掉落对拍（PORT-CLIENT-060，L0）。
use mc_client::ore_resource::{ore_aux, ore_resource, ore_resource_count};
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
fn golden_ore_resource_matches_cpp() {
    let json = read_golden("client/ore_resource.json");
    let mut checks = 0usize;

    let gr = case_lines(&json, "resource");
    for (i, id) in [16i32, 129, 21, 42].iter().enumerate() {
        assert_eq!(
            sfield(gr[i], "args"),
            ore_resource(*id).to_string(),
            "resource {i}"
        );
        checks += 1;
    }

    let gc = case_lines(&json, "count");
    for i in 0..3 {
        let id = [16, 21, 21][i];
        let r = [0, 0, 4][i];
        assert_eq!(
            sfield(gc[i], "args"),
            ore_resource_count(id, r).to_string(),
            "count {i}"
        );
        checks += 1;
    }

    let ga = case_lines(&json, "aux");
    for (i, id) in [16i32, 21, 129].iter().enumerate() {
        assert_eq!(sfield(ga[i], "args"), ore_aux(*id).to_string(), "aux {i}");
        checks += 1;
    }

    assert!(checks >= 10, "检查点过少: {checks}");
}
