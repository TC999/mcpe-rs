//! 面 UV 对拍（PORT-CLIENT-091，L0）。
use mc_client::face_uv::{face_uv, face_verts, row_y};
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
fn golden_face_uv_matches_cpp() {
    let json = read_golden("client/face_uv.json");
    let mut checks = 0usize;

    let gu = case_lines(&json, "uv");
    let cases = [
        (14i32, 0.0f32, 1.0f32, 0.0f32, 1.0f32),
        (14, 0.0, 0.5, 0.0, 0.5),
        (14, -0.1, 1.0, 0.0, 1.0),
        (14, 0.0, 1.0, 0.0, 1.1),
        (31, 0.25, 0.75, 0.25, 0.75),
    ];
    for (i, (tex, x0, x1, z0, z1)) in cases.iter().enumerate() {
        let uv = face_uv(*tex, *x0, *x1, *z0, *z1);
        assert_eq!(
            sfield(gu[i], "args"),
            format!(
                "{}:{}:{}:{}",
                bits(uv.u0),
                bits(uv.u1),
                bits(uv.v0),
                bits(uv.v1)
            ),
            "uv {i}"
        );
        checks += 1;
    }

    let gv = case_lines(&json, "verts");
    let (x0, y0, z0, x1, y1, z1) = face_verts(5.0, 6.0, 7.0, (0.1, 0.2, 0.3, 0.9, 1.0, 0.7));
    assert_eq!(
        sfield(gv[0], "args"),
        format!(
            "{}:{}:{}:{}:{}:{}",
            bits(x0),
            bits(y0),
            bits(z0),
            bits(x1),
            bits(y1),
            bits(z1)
        ),
        "verts"
    );
    checks += 1;

    let gr = case_lines(&json, "rowY");
    assert_eq!(sfield(gr[0], "args"), bits(row_y(4.0)), "rowY");
    checks += 1;

    assert!(checks >= 7, "检查点过少: {checks}");
}
