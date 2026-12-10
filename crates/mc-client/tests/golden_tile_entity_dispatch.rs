//! 方块实体调度对拍（PORT-CLIENT-110，L0）。
use mc_client::tile_entity_dispatch::{
    prepare, should_render_tile, tile_distance_to_sqr, tile_render_pos,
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
fn golden_tile_entity_dispatch_matches_cpp() {
    let json = read_golden("client/tile_entity_dispatch.json");
    let mut checks = 0usize;

    let gp = case_lines(&json, "prepare");
    let c1 = prepare(
        (10.0, 30.0),
        (-5.0, 5.0),
        ((0.0, 10.0), (60.0, 70.0), (0.0, -10.0)),
        0.25,
    );
    let got1 = format!(
        "{}:{}:{}:{}:{}",
        bits(c1.player_rot_y),
        bits(c1.player_rot_x),
        bits(c1.x),
        bits(c1.y),
        bits(c1.z)
    );
    assert_eq!(sfield(gp[0], "args"), got1, "prepare 0");

    let c2 = prepare(
        (10.0, 30.0),
        (-5.0, 5.0),
        ((0.0, 10.0), (60.0, 70.0), (0.0, -10.0)),
        1.0,
    );
    let got2 = format!(
        "{}:{}:{}:{}:{}",
        bits(c2.player_rot_y),
        bits(c2.player_rot_x),
        bits(c2.x),
        bits(c2.y),
        bits(c2.z)
    );
    assert_eq!(sfield(gp[1], "args"), got2, "prepare 1");
    checks += 2;

    let gc = case_lines(&json, "cull");
    let cs = [
        ((0.0f32, 0.0f32, 0.0f32), (0.0f32, 0.0f32, 0.0f32)),
        ((0.0, 0.0, 63.9), (0.0, 0.0, 0.0)),
        ((0.0, 0.0, 64.0), (0.0, 0.0, 0.0)),
        ((100.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
    ];
    for (i, (e, cam)) in cs.iter().enumerate() {
        let got = format!(
            "{}:{}",
            bits(tile_distance_to_sqr(*e, *cam)),
            should_render_tile(*e, *cam) as i32
        );
        assert_eq!(sfield(gc[i], "args"), got, "cull {i}");
        checks += 1;
    }

    let gpos = case_lines(&json, "pos");
    let (x, y, z) = tile_render_pos((10.0, 60.0, -5.0), (0.5, 0.25, 0.25));
    assert_eq!(
        sfield(gpos[0], "args"),
        format!("{}:{}:{}", bits(x), bits(y), bits(z)),
        "pos"
    );
    checks += 1;

    assert!(checks >= 7, "检查点过少: {checks}");
}
