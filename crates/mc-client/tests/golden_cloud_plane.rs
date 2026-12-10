//! 云层平面对拍（PORT-CLIENT-107，L0）。
use mc_client::cloud_plane::{cloud_grid_points, cloud_plane};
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
fn golden_cloud_plane_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("client/cloud_plane.json");
    let mut checks = 0usize;

    let gp = case_lines(&json, "plane");
    let cases = [
        (
            (0.0f32, 100.0f32, 0.0f32),
            (0.0f32, 100.0f32, 0.0f32),
            0.5f32,
            0i32,
        ),
        ((100.0, 120.0, -50.0), (90.0, 118.0, -45.0), 0.25, 6000),
        (
            (-3000.0, 64.0, 4000.0),
            (-3010.0, 64.0, 3990.0),
            0.75,
            12000,
        ),
        ((5.0, 70.0, 5.0), (5.0, 70.0, 5.0), 1.0, 100),
    ];
    for (i, (p, o, a, t)) in cases.iter().enumerate() {
        let pl = cloud_plane(*p, *o, *a, *t);
        let got = format!(
            "{}:{}:{}:{}:{}",
            bits(pl.y),
            bits(pl.uo),
            bits(pl.vo),
            bits(pl.xo),
            bits(pl.zo)
        );
        assert_eq!(sfield(gp[i], "args"), got, "plane {i}");
        checks += 1;
    }

    let gg = case_lines(&json, "grid");
    let pts = cloud_grid_points();
    let first = pts[0];
    let last = pts[pts.len() - 1];
    let got = format!(
        "{}:{}:{}:{}:{}",
        pts.len(),
        first.0,
        first.1,
        last.0,
        last.1
    );
    assert_eq!(sfield(gg[0], "args"), got, "grid");
    checks += 1;

    assert!(checks >= 5, "检查点过少: {checks}");
}
