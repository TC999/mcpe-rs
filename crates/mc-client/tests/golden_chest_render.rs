//! 箱子渲染对拍（PORT-CLIENT-108，L0）。
use mc_client::chest_render::{
    chest_extra_translate, chest_lid_angle, chest_openness, chest_rotation,
};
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
fn golden_chest_render_matches_cpp() {
    let json = read_golden("client/chest_render.json");
    let mut checks = 0usize;

    let gr = case_lines(&json, "rot");
    for (i, d) in [0i32, 2, 3, 4, 5, 1].iter().enumerate() {
        assert_eq!(sfield(gr[i], "args"), bits(chest_rotation(*d)), "rot {i}");
        checks += 1;
    }

    let gt = case_lines(&json, "translate");
    let tcases = [
        (2i32, true, false),
        (2, false, true),
        (5, false, true),
        (3, true, true),
    ];
    for (i, (d, e, s)) in tcases.iter().enumerate() {
        let (x, y, z) = chest_extra_translate(*d, *e, *s);
        assert_eq!(
            sfield(gt[i], "args"),
            format!("{}:{}:{}", bits(x), bits(y), bits(z)),
            "translate {i}"
        );
        checks += 1;
    }

    let go = case_lines(&json, "openness");
    let ocases = [
        (0.5f32, 0.0f32, 0.5f32, None, None),
        (0.5, 0.0, 0.5, Some((0.9, 0.8)), None),
        (0.2, 0.2, 0.5, None, Some((0.8, 0.0))),
        (0.6, 0.2, 0.5, None, None),
    ];
    for (i, (op, oop, a, n, w)) in ocases.iter().enumerate() {
        assert_eq!(
            sfield(go[i], "args"),
            bits(chest_openness(*op, *oop, *a, *n, *w)),
            "openness {i}"
        );
        checks += 1;
    }

    let gl = case_lines(&json, "lid");
    for (i, o) in [0.0f32, 0.5, 1.0].iter().enumerate() {
        assert_eq!(sfield(gl[i], "args"), bits(chest_lid_angle(*o)), "lid {i}");
        checks += 1;
    }

    assert!(checks >= 17, "检查点过少: {checks}");
}
