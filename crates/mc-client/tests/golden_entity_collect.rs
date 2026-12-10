//! 实体筛选对拍（PORT-CLIENT-105，L0）。
use mc_client::entity_collect::{interpolate, should_collect, EntityFrameSuppress, EntityView};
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
fn ev(tgt: bool, is_p: bool, sleep: bool, sr: bool, vis: bool, chunk: bool) -> EntityView {
    EntityView {
        is_camera_target: tgt,
        is_player: is_p,
        is_sleeping: sleep,
        should_render: sr,
        culler_visible: vis,
        has_chunk: chunk,
        renderer_id: 0,
    }
}

#[test]
fn golden_entity_collect_matches_cpp() {
    let json = read_golden("client/entity_collect.json");
    let mut checks = 0usize;

    let gl = case_lines(&json, "lerp");
    for (i, (o, n, a)) in [(0.0f32, 10.0f32, 0.5f32), (5.0, 5.0, 0.3), (-2.0, 8.0, 1.0)]
        .iter()
        .enumerate()
    {
        assert_eq!(
            sfield(gl[i], "args"),
            bits(interpolate(*o, *n, *a)),
            "lerp {i}"
        );
        checks += 1;
    }

    let gs = case_lines(&json, "suppress");
    let mut s = EntityFrameSuppress::new(3);
    let mut acc = 0i32;
    for _ in 0..5 {
        acc = acc * 2 + if s.skip_this_frame() { 1 } else { 0 };
    }
    assert_eq!(sfield(gs[0], "args"), acc.to_string(), "suppress");
    checks += 1;

    let gc = case_lines(&json, "collect");
    let cases = [
        (ev(false, false, false, true, true, true), 0),
        (ev(false, false, false, false, true, true), 0),
        (ev(false, false, false, true, false, true), 0),
        (ev(true, true, false, true, true, true), 0),
        (ev(true, true, false, true, true, true), 1),
        (ev(true, false, false, true, true, true), 0),
        (ev(false, false, false, true, true, false), 0),
        (ev(true, true, true, true, true, true), 0),
    ];
    for (i, (e, tpv)) in cases.iter().enumerate() {
        assert_eq!(
            sfield(gc[i], "args"),
            (should_collect(e, *tpv) as i32).to_string(),
            "collect {i}"
        );
        checks += 1;
    }

    assert!(checks >= 12, "检查点过少: {checks}");
}
