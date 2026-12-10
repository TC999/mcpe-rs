//! 面剔除对拍（PORT-CLIENT-068，L0）。
use mc_client::face_cull::{should_render_face, FaceQuery};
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

fn q(x: i32, y: i32, z: i32, yy0: f32, xx1: f32, neighbor: Option<(i32, bool)>) -> FaceQuery {
    FaceQuery {
        x,
        y,
        z,
        xx0: 0.0,
        yy0,
        zz0: 0.0,
        xx1,
        yy1: 1.0,
        zz1: 1.0,
        neighbor,
    }
}

#[test]
fn golden_face_cull_matches_cpp() {
    let json = read_golden("client/face_cull.json");
    let mut checks = 0usize;

    let gc = case_lines(&json, "cull");
    // golden[0] 是占位；真实 case 从 1 开始
    assert_eq!(
        sfield(gc[1], "args"),
        (should_render_face(&q(0, 0, 0, 0.0, 1.0, None), 1) as i32).to_string(),
        "cull 1"
    );
    assert_eq!(
        sfield(gc[2], "args"),
        (should_render_face(&q(0, 0, 0, 0.0, 1.0, Some((1, true))), 1) as i32).to_string(),
        "cull 2"
    );
    assert_eq!(
        sfield(gc[3], "args"),
        (should_render_face(&q(0, 0, 0, 0.0, 1.0, Some((78, true))), 1) as i32).to_string(),
        "cull 3"
    );
    assert_eq!(
        sfield(gc[4], "args"),
        (should_render_face(&q(0, -1, 0, 0.0, 1.0, Some((1, true))), 0) as i32).to_string(),
        "cull 4"
    );
    assert_eq!(
        sfield(gc[5], "args"),
        (should_render_face(&q(0, 0, 0, 0.2, 1.0, Some((1, true))), 0) as i32).to_string(),
        "cull 5"
    );
    assert_eq!(
        sfield(gc[6], "args"),
        (should_render_face(&q(0, 0, 0, 0.0, 0.5, Some((1, true))), 5) as i32).to_string(),
        "cull 6"
    );
    assert_eq!(
        sfield(gc[7], "args"),
        (should_render_face(&q(-1, 0, 0, 0.0, 1.0, Some((1, true))), 4) as i32).to_string(),
        "cull 7"
    );
    checks += 7;

    assert!(checks >= 7, "检查点过少: {checks}");
}
