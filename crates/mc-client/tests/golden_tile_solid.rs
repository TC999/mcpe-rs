//! 方块碰撞判定对拍（PORT-CLIENT-049，L0）。
use mc_client::tile_solid::{extinguish_offset, is_solid_blocking_tile, is_solid_render_tile};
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

#[test]
fn golden_tile_solid_matches_cpp() {
    let json = read_golden("client/tile_solid.json");
    let mut checks = 0usize;

    let gs = case_lines(&json, "solid");
    let cases: [Option<(bool, bool)>; 5] = [
        Some((true, true)),
        Some((true, false)),
        Some((false, true)),
        Some((false, false)),
        None,
    ];
    for (i, t) in cases.iter().enumerate() {
        assert_eq!(
            sfield(gs[i], "args"),
            (is_solid_blocking_tile(*t) as i32).to_string(),
            "solid {i}"
        );
        checks += 1;
    }
    assert!(!is_solid_render_tile(None));
    checks += 1;

    let go = case_lines(&json, "offset");
    for (i, face) in (0..6).enumerate() {
        let (x, y, z) = extinguish_offset(face);
        assert_eq!(sfield(go[i], "args"), format!("{x},{y},{z}"), "offset {i}");
        checks += 1;
    }

    assert!(checks >= 11, "检查点过少: {checks}");
}
