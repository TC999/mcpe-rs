//! 门板渲染对拍（PORT-CLIENT-085，L0）。
use mc_client::door_render::{door_face_brightness, door_face_texture, FaceBrightness};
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
fn golden_door_render_matches_cpp() {
    let json = read_golden("client/door_render.json");
    let mut checks = 0usize;

    let gb = case_lines(&json, "bright");
    let cases = [
        (0.4f32, 0.9f32, false, 0i32),
        (0.4, 0.9, true, 0),
        (0.4, 0.9, false, 5),
        (0.4, 0.9, true, 5),
        (0.0, 0.0, false, 0),
        (0.7, 0.3, true, 0),
    ];
    for (i, (neighbor, center, partial, light)) in cases.iter().enumerate() {
        let fb = FaceBrightness {
            neighbor: *neighbor,
            center: *center,
            partial: *partial,
            light_emission: *light,
        };
        assert_eq!(
            sfield(gb[i], "args"),
            bits(door_face_brightness(&fb)),
            "bright {i}"
        );
        checks += 1;
    }

    let gt = case_lines(&json, "tex");
    for (i, tex) in [15i32, 0, -15, -1].iter().enumerate() {
        let (t, flip) = door_face_texture(*tex);
        assert_eq!(
            sfield(gt[i], "args"),
            format!("{}:{}", t, flip as i32),
            "tex {i}"
        );
        checks += 1;
    }

    assert!(checks >= 10, "检查点过少: {checks}");
}
