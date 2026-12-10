//! 物品文本颜色对拍（PORT-CLIENT-051，L0）。
use mc_client::item_text_color::{item_text_color, RGB_ACTIVE, RGB_INACTIVE, RGB_INACTIVE_SHADOW};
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
fn golden_item_text_color_matches_cpp() {
    let json = read_golden("client/item_text_color.json");
    let mut checks = 0usize;

    let gc = case_lines(&json, "color");
    for (i, is_active) in (0..2).enumerate() {
        let (c1, c2) = item_text_color(is_active == 0);
        assert_eq!(
            sfield(gc[i], "args"),
            format!("{:x}:{:x}", c1, c2),
            "color {i}"
        );
        checks += 1;
    }

    assert_eq!(RGB_ACTIVE, 0xfff0f0f0);
    assert_eq!(RGB_INACTIVE, 0xc0635558);
    assert_eq!(RGB_INACTIVE_SHADOW, 0xc0aaaaaa);
    checks += 3;

    assert!(checks >= 5, "检查点过少: {checks}");
}
