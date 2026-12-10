//! 水/火屏幕效果对拍（PORT-CLIENT-074，L0）。
use mc_client::screen_effect::{fire_layers, water_overlay};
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
fn golden_screen_effect_matches_cpp() {
    let json = read_golden("client/screen_effect.json");
    let mut checks = 0usize;

    // 水
    let gw = case_lines(&json, "water");
    let w = water_overlay(128.0, 64.0);
    let got = format!(
        "{},{}|{},{}|{},{}|{},{}|{}",
        bits(w.uvs[0].0),
        bits(w.uvs[0].1),
        bits(w.uvs[1].0),
        bits(w.uvs[1].1),
        bits(w.uvs[2].0),
        bits(w.uvs[2].1),
        bits(w.uvs[3].0),
        bits(w.uvs[3].1),
        bits(w.alpha)
    );
    assert_eq!(sfield(gw[0], "args"), got, "water");
    checks += 1;

    // 火
    let gf = case_lines(&json, "fire");
    let layers = fire_layers(31);
    for (i, layer) in layers.iter().enumerate() {
        let (u0, v0) = layer.uvs[2];
        let (u1, v1) = layer.uvs[0];
        let got = format!(
            "{},{},{},{}|{}|{}",
            bits(u0),
            bits(u1),
            bits(v0),
            bits(v1),
            bits(layer.translate.0),
            bits(layer.rotate_y)
        );
        assert_eq!(sfield(gf[i], "args"), got, "fire {i}");
        checks += 1;
    }

    assert!(checks >= 3, "检查点过少: {checks}");
}
