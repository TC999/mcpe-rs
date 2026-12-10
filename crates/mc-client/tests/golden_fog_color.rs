//! 雾色对拍（PORT-CLIENT-099，L0）。
use mc_client::fog_color::{fog_color, LiquidKind};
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
fn golden_fog_color_matches_cpp() {
    let json = read_golden("client/fog_color.json");
    let mut checks = 0usize;

    let gf = case_lines(&json, "fog");
    let fog = (0.2f32, 0.3, 0.4);
    let sky = (0.8f32, 0.9, 1.0);
    let cases = [
        (0.25f32, LiquidKind::None, 0.5f32, 1.0f32, 0.0f32, false),
        (1.0, LiquidKind::None, 0.5, 1.0, 0.5, false),
        (0.25, LiquidKind::Water, 0.5, 1.0, 0.0, false),
        (0.25, LiquidKind::Lava, 0.5, 1.0, 0.0, false),
        (0.25, LiquidKind::None, 0.5, 1.0, 0.0, true),
    ];
    for (i, (w, liquid, bro, br, a, anaglyph)) in cases.iter().enumerate() {
        let (r, g, b) = fog_color(fog, sky, *w, *liquid, *bro, *br, *a, *anaglyph);
        assert_eq!(
            sfield(gf[i], "args"),
            format!("{}:{}:{}", bits(r), bits(g), bits(b)),
            "fog {i}"
        );
        checks += 1;
    }

    assert!(checks >= 5, "检查点过少: {checks}");
}
