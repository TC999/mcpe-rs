//! 面亮度分级对拍（PORT-CLIENT-082，L0）。
use mc_client::face_shade::{face_factor, shade_face, INSET};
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
fn golden_face_shade_matches_cpp() {
    let json = read_golden("client/face_shade.json");
    let mut checks = 0usize;

    let gf = case_lines(&json, "factor");
    for (face, line) in gf.iter().enumerate() {
        assert_eq!(
            sfield(line, "args"),
            bits(face_factor(face as i32)),
            "factor {face}"
        );
        checks += 1;
    }

    let gs = case_lines(&json, "shade");
    let rgb = (0.8f32, 0.6, 0.4);
    for (face, line) in gs.iter().enumerate() {
        let (r, g, b) = shade_face(rgb, face_factor(face as i32), 0.75);
        assert_eq!(
            sfield(line, "args"),
            format!("{}:{}:{}", bits(r), bits(g), bits(b)),
            "shade {face}"
        );
        checks += 1;
    }

    let gi = case_lines(&json, "inset");
    assert_eq!(sfield(gi[0], "args"), bits(INSET), "inset");
    checks += 1;

    assert!(checks >= 13, "检查点过少: {checks}");
}
