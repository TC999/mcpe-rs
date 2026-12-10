//! 容器 setItem 对拍（PORT-CLIENT-053，L0）。
use mc_client::chest_set_item::set_item;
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
fn golden_chest_set_item_matches_cpp() {
    let json = read_golden("client/chest_set_item.json");
    let mut checks = 0usize;

    let gs = case_lines(&json, "set");
    let cases: [(bool, i32, i32); 5] = [
        (false, 0, 64),
        (true, 10, 64),
        (true, 100, 64),
        (true, 65, 64),
        (true, 0, 64),
    ];
    for (i, (has, count, max_stack)) in cases.iter().enumerate() {
        let item = if *has { Some(*count) } else { None };
        let (out, changed) = set_item(item, *max_stack);
        let got = out
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-999".to_string());
        assert_eq!(sfield(gs[i], "args"), got, "set {i}");
        assert!(changed, "set changed {i}");
        checks += 1;
    }

    assert!(checks >= 5, "检查点过少: {checks}");
}
