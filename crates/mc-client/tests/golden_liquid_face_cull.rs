//! 液体面剔除对拍（PORT-CLIENT-069，L0）。
use mc_client::face_cull::FaceQuery;
use mc_client::liquid_face_cull::{liquid_should_render_face, NeighborMaterial};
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

fn q(neighbor: Option<(i32, bool)>) -> FaceQuery {
    FaceQuery {
        x: 0,
        y: 0,
        z: 0,
        xx0: 0.0,
        yy0: 0.0,
        zz0: 0.0,
        xx1: 1.0,
        yy1: 1.0,
        zz1: 1.0,
        neighbor,
    }
}

#[test]
fn golden_liquid_face_cull_matches_cpp() {
    let json = read_golden("client/liquid_face_cull.json");
    let mut checks = 0usize;

    let gl = case_lines(&json, "lcull");
    // case 0：同材质 → false
    assert_eq!(
        sfield(gl[0], "args"),
        (liquid_should_render_face(&q(Some((1, true))), NeighborMaterial::Same, 1) as i32)
            .to_string(),
        "lcull 0"
    );
    // case 1：冰 → false
    assert_eq!(
        sfield(gl[1], "args"),
        (liquid_should_render_face(&q(Some((1, true))), NeighborMaterial::Ice, 1) as i32)
            .to_string(),
        "lcull 1"
    );
    // case 2：其他 + 空 + face0 → true
    assert_eq!(
        sfield(gl[2], "args"),
        (liquid_should_render_face(&q(None), NeighborMaterial::Other, 0) as i32).to_string(),
        "lcull 2"
    );
    // case 3：其他 + 实心 + face1 → true
    assert_eq!(
        sfield(gl[3], "args"),
        (liquid_should_render_face(&q(Some((1, true))), NeighborMaterial::Other, 1) as i32)
            .to_string(),
        "lcull 3"
    );
    // case 4：其他 + 空 + face1 → true
    assert_eq!(
        sfield(gl[4], "args"),
        (liquid_should_render_face(&q(None), NeighborMaterial::Other, 1) as i32).to_string(),
        "lcull 4"
    );
    // case 5：其他 + 实心 + face0 → false
    assert_eq!(
        sfield(gl[5], "args"),
        (liquid_should_render_face(&q(Some((1, true))), NeighborMaterial::Other, 0) as i32)
            .to_string(),
        "lcull 5"
    );
    // case 6：其他 + 非实心 + face0 → true
    assert_eq!(
        sfield(gl[6], "args"),
        (liquid_should_render_face(&q(Some((1, false))), NeighborMaterial::Other, 0) as i32)
            .to_string(),
        "lcull 6"
    );
    checks += 7;

    assert!(checks >= 7, "检查点过少: {checks}");
}
