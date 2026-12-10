//! 渲染形状白名单对拍（PORT-CLIENT-079，L0）。
use mc_client::render_shape::{can_render_shape, held_item_uses_3d};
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
fn golden_render_shape_matches_cpp() {
    let json = read_golden("client/render_shape.json");
    let mut checks = 0usize;

    let gc = case_lines(&json, "canrender");
    let shapes = [0i32, 10, 11, 13, 21, 1, 2, 3, 4, 7, 18, 19, -1];
    for (i, s) in shapes.iter().enumerate() {
        assert_eq!(
            sfield(gc[i], "args"),
            (can_render_shape(*s) as i32).to_string(),
            "canrender {i}"
        );
        checks += 1;
    }

    let gh = case_lines(&json, "held3d");
    for (i, (id, shape)) in [(1i32, 0i32), (1, 1), (300, 0), (300, 1), (256, 0)]
        .iter()
        .enumerate()
    {
        assert_eq!(
            sfield(gh[i], "args"),
            (held_item_uses_3d(*id, *shape) as i32).to_string(),
            "held3d {i}"
        );
        checks += 1;
    }

    assert!(checks >= 17, "检查点过少: {checks}");
}
