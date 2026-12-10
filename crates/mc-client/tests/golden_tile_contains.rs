//! 坐标包含对拍（PORT-CLIENT-061，L0）。
use mc_client::tile_contains::TileShape;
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
fn golden_tile_contains_matches_cpp() {
    let json = read_golden("client/tile_contains.json");
    let mut checks = 0usize;

    let gc = case_lines(&json, "contains");
    let shape = TileShape {
        xx0: 0.0,
        yy0: 0.0,
        zz0: 0.0,
        xx1: 4.0,
        yy1: 2.0,
        zz1: 4.0,
    };
    for (i, _) in gc.iter().enumerate() {
        let v = [
            (2.0, 1.0, 2.0),
            (5.0, 1.0, 2.0),
            (2.0, 3.0, 2.0),
            (2.0, 1.0, 5.0),
            (0.0, 0.0, 0.0),
            (4.0, 0.0, 0.0),
            (0.0, 2.0, 0.0),
            (0.0, 0.0, 4.0),
        ][i];
        let got = format!(
            "{}:{}:{}",
            shape.contains_x(v) as i32,
            shape.contains_y(v) as i32,
            shape.contains_z(v) as i32
        );
        assert_eq!(sfield(gc[i], "args"), got, "contains {i}");
        checks += 1;
    }

    assert!(checks >= 5, "检查点过少: {checks}");
}
