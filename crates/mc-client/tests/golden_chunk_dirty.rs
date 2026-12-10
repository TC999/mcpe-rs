//! 区块脏标记对拍（PORT-CLIENT-101，L0）。
use mc_client::chunk_dirty::{
    distance_to_sqr, layer_action, squished_distance_to_sqr, ChunkDirty, LayerAction,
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
fn golden_chunk_dirty_matches_cpp() {
    let json = read_golden("client/chunk_dirty.json");
    let mut checks = 0usize;

    // 脏标记三态
    let gd = case_lines(&json, "dirty");
    let mut c = ChunkDirty::default();
    assert_eq!(
        sfield(gd[0], "args"),
        (c.is_dirty() as i32).to_string(),
        "dirty 0"
    );
    c.set_dirty();
    assert_eq!(
        sfield(gd[1], "args"),
        (c.is_dirty() as i32).to_string(),
        "dirty 1"
    );
    c.set_clean();
    assert_eq!(
        sfield(gd[2], "args"),
        (c.is_dirty() as i32).to_string(),
        "dirty 2"
    );
    checks += 3;

    // 两种距离
    let gdist = case_lines(&json, "dist");
    let cases = [
        ((0.0f32, 64.0f32, 0.0f32), (10.0f32, 64.0f32, 10.0f32)),
        ((0.0, 64.0, 0.0), (0.0, 80.0, 0.0)),
        ((1.0, 2.0, 3.0), (4.0, 5.0, 6.0)),
    ];
    for (i, (chunk, player)) in cases.iter().enumerate() {
        let got = format!(
            "{}:{}",
            bits(distance_to_sqr(*chunk, *player)),
            bits(squished_distance_to_sqr(*chunk, *player))
        );
        assert_eq!(sfield(gdist[i], "args"), got, "dist {i}");
        checks += 1;
    }

    // 图层分发
    let gl = case_lines(&json, "layer");
    let pairs = [(0i32, 0i32), (1, 0), (0, 1), (2, 1), (1, 1), (-1, 0)];
    for (i, (tl, cl)) in pairs.iter().enumerate() {
        let got = match layer_action(*tl, *cl) {
            LayerAction::Skip => 0,
            LayerAction::Tesselate => 1,
            LayerAction::NextLayer => 2,
        };
        assert_eq!(sfield(gl[i], "args"), got.to_string(), "layer {i}");
        checks += 1;
    }

    assert!(checks >= 12, "检查点过少: {checks}");
}
