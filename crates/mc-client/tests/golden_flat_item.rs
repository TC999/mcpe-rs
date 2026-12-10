//! flat 物品对拍（PORT-CLIENT-078，L0）。
use mc_client::flat_item::{
    border_left_x, border_right_x, border_uv_u, border_uv_v, border_y_plus, flat_item_faces,
    flat_placement,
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
fn golden_flat_item_matches_cpp() {
    let json = read_golden("client/flat_item.json");
    let mut checks = 0usize;

    let gf = case_lines(&json, "faces");
    let faces = flat_item_faces(1.0);
    let mut parts = Vec::new();
    for quad in faces.iter() {
        for v in quad.iter() {
            parts.push(format!("{},{},{}", bits(v.0), bits(v.1), bits(v.2)));
        }
    }
    assert_eq!(sfield(gf[0], "args"), parts.join("|"), "faces");
    checks += 1;

    let gb = case_lines(&json, "border");
    let (u0, u1, v0, v1) = (0.5f32, 0.6f32, 0.2f32, 0.3f32);
    for (i, idx) in [0i32, 15].iter().enumerate() {
        let got = format!(
            "{}:{}:{}:{}:{}",
            bits(border_left_x(1.0, *idx)),
            bits(border_right_x(1.0, *idx)),
            bits(border_y_plus(1.0, *idx)),
            bits(border_uv_u(u0, u1, *idx)),
            bits(border_uv_v(v0, v1, *idx))
        );
        assert_eq!(sfield(gb[i], "args"), got, "border {i}");
        checks += 1;
    }

    let gp = case_lines(&json, "placement");
    let p = flat_placement();
    let got = format!(
        "{}:{}:{}|{}|{}:{}|{}:{}:{}",
        bits(p.translate1.0),
        bits(p.translate1.1),
        bits(p.translate1.2),
        bits(p.scale),
        bits(p.rotate_y),
        bits(p.rotate_z),
        bits(p.translate2.0),
        bits(p.translate2.1),
        bits(p.translate2.2)
    );
    assert_eq!(sfield(gp[0], "args"), got, "placement");
    checks += 1;

    assert!(checks >= 4, "检查点过少: {checks}");
}
