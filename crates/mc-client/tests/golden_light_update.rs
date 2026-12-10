//! 亮度更新对拍（PORT-CLIENT-115，L0）。
use mc_client::light_update::{
    layer_brightness_edge, update_light_action, LightAction, LightLayer,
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
fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}
fn code(a: LightAction) -> i32 {
    match a {
        LightAction::Skip => 0,
        LightAction::Update => 1,
        LightAction::Unchanged => 2,
    }
}

#[test]
fn golden_light_update_matches_cpp() {
    let json = read_golden("client/light_update.json");
    let mut checks = 0usize;

    let ga = case_lines(&json, "action");
    let cases = [
        (LightLayer::Sky, false, true, false, 0, 0, 0),
        (LightLayer::Sky, true, true, false, 5, 0, 0),
        (LightLayer::Sky, false, false, false, 5, 0, 0),
        (LightLayer::Sky, false, true, true, 10, 0, 0),
        (LightLayer::Sky, false, true, true, 15, 0, 0),
        (LightLayer::Block, false, true, false, 3, 7, 0),
        (LightLayer::Block, false, true, false, 7, 7, 0),
        (LightLayer::Block, false, true, false, 5, 3, 5),
    ];
    for (i, (layer, ceil, chunk, lit, cur, emis, exp)) in cases.iter().enumerate() {
        let got = code(update_light_action(
            *layer, *ceil, *chunk, *cur, *lit, *emis, *exp,
        ));
        assert_eq!(sfield(ga[i], "args"), got.to_string(), "action {i}");
        checks += 1;
    }

    let ge = case_lines(&json, "edge");
    let ecases = [
        (LightLayer::Sky, -1i32),
        (LightLayer::Sky, 127),
        (LightLayer::Sky, 128),
        (LightLayer::Block, -1),
        (LightLayer::Block, 200),
        (LightLayer::Sky, 0),
    ];
    for (i, (layer, y)) in ecases.iter().enumerate() {
        let got = match layer_brightness_edge(*layer, *y, 128) {
            Some(v) => v.to_string(),
            None => "none".to_string(),
        };
        assert_eq!(sfield(ge[i], "args"), got, "edge {i}");
        checks += 1;
    }

    assert!(checks >= 14, "检查点过少: {checks}");
}
