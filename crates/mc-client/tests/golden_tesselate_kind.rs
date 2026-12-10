//! 方块形状分发对拍（PORT-CLIENT-080，L0）。
use mc_client::tesselate_kind::{tesselate_kind, TesselateKind};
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

fn name(k: TesselateKind) -> &'static str {
    match k {
        TesselateKind::Block => "Block",
        TesselateKind::Water => "Water",
        TesselateKind::Cactus => "Cactus",
        TesselateKind::Cross => "Cross",
        TesselateKind::Stem => "Stem",
        TesselateKind::Row => "Row",
        TesselateKind::Torch => "Torch",
        TesselateKind::Ladder => "Ladder",
        TesselateKind::Door => "Door",
        TesselateKind::Stairs => "Stairs",
        TesselateKind::Fence => "Fence",
        TesselateKind::FenceGate => "FenceGate",
        TesselateKind::None => "None",
    }
}

#[test]
fn golden_tesselate_kind_matches_cpp() {
    let json = read_golden("client/tesselate_kind.json");
    let mut checks = 0usize;

    let gk = case_lines(&json, "kind");
    let shapes = [0i32, 4, 13, 1, 19, 6, 2, 8, 7, 10, 11, 21, 3, 99];
    for (i, s) in shapes.iter().enumerate() {
        assert_eq!(sfield(gk[i], "args"), name(tesselate_kind(*s)), "kind {i}");
        checks += 1;
    }

    assert!(checks >= 14, "检查点过少: {checks}");
}
