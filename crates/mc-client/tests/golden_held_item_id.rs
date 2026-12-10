//! 手持物品 ID/UV 对拍（PORT-CLIENT-077，L0）。
use mc_client::held_item_id::{item_icon_uv, remap_item_id, uses_3d_render};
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
fn golden_held_item_id_matches_cpp() {
    let json = read_golden("client/held_item_id.json");
    let mut checks = 0usize;

    let gr = case_lines(&json, "remap");
    let cases = [(35, 3), (17, 1), (6, 2), (44, 5), (18, 7), (1, 0)];
    for (i, (id, aux)) in cases.iter().enumerate() {
        assert_eq!(
            sfield(gr[i], "args"),
            remap_item_id(*id, *aux).to_string(),
            "remap {i}"
        );
        checks += 1;
    }

    let gu = case_lines(&json, "uv");
    let (u0, u1, v0, v1) = item_icon_uv(37);
    assert_eq!(
        sfield(gu[0], "args"),
        format!("{}:{}:{}:{}", bits(u0), bits(u1), bits(v0), bits(v1)),
        "uv"
    );
    checks += 1;

    let g3 = case_lines(&json, "render3d");
    for (i, (id, can)) in [
        (1i32, true),
        (1, false),
        (300, true),
        (300, false),
        (256, true),
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(
            sfield(g3[i], "args"),
            (uses_3d_render(*id, *can) as i32).to_string(),
            "render3d {i}"
        );
        checks += 1;
    }

    assert!(checks >= 11, "检查点过少: {checks}");
}
