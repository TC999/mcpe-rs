//! 容器 getItem 对拍（PORT-CLIENT-054，L0）。
use mc_client::filling_container::FillingContainer;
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
fn golden_filling_container_matches_cpp() {
    let json = read_golden("client/filling_container.json");
    let mut checks = 0usize;

    let fc = FillingContainer {
        total_slots: 10,
        linked_slots: 3,
        items: vec![
            Some(0),
            Some(11),
            Some(0),
            Some(13),
            Some(0),
            Some(15),
            Some(0),
            Some(17),
            Some(0),
            Some(19),
        ],
        links: vec![7, 2, 5],
    };

    let gs = case_lines(&json, "size");
    assert_eq!(sfield(gs[0], "args"), fc.container_size().to_string());
    checks += 1;

    let gi = case_lines(&json, "item");
    for (i, slot) in [-1i32, 3, 9, 0, 1, 2, 10, 5].iter().enumerate() {
        let got = fc
            .get_item(*slot)
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-999".to_string());
        assert_eq!(sfield(gi[i], "args"), got, "item {i}");
        checks += 1;
    }

    assert!(checks >= 9, "检查点过少: {checks}");
}
