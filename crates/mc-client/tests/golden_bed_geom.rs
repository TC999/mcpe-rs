//! 床顶面 UV 对拍（PORT-CLIENT-098，L0）。
use mc_client::bed_geom::{bed_top_uv, bed_uv_base};
use mc_client::fence_gate::{DIRECTION_EAST, DIRECTION_NORTH, DIRECTION_SOUTH, DIRECTION_WEST};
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
fn golden_bed_geom_matches_cpp() {
    let json = read_golden("client/bed_geom.json");
    let mut checks = 0usize;

    let gu = case_lines(&json, "uv");
    let dirs = [
        DIRECTION_WEST,
        DIRECTION_SOUTH,
        DIRECTION_NORTH,
        DIRECTION_EAST,
    ];
    for (i, dir) in dirs.iter().enumerate() {
        let t = bed_top_uv(40, *dir);
        let got = format!(
            "{}:{}:{}:{}:{}:{}:{}:{}",
            bits(t.top_left_u),
            bits(t.top_right_u),
            bits(t.top_left_v),
            bits(t.top_right_v),
            bits(t.bottom_left_u),
            bits(t.bottom_right_u),
            bits(t.bottom_left_v),
            bits(t.bottom_right_v)
        );
        assert_eq!(sfield(gu[i], "args"), got, "uv {i}");
        checks += 1;
    }

    let gb = case_lines(&json, "base");
    let (u0, u1, v0, v1) = bed_uv_base(40);
    assert_eq!(
        sfield(gb[0], "args"),
        format!("{}:{}:{}:{}", bits(u0), bits(u1), bits(v0), bits(v1)),
        "base"
    );
    checks += 1;

    assert!(checks >= 5, "检查点过少: {checks}");
}
