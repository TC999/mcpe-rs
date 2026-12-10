//! 区块范围对拍（PORT-CLIENT-103，L0）。
use mc_client::chunk_grid::{chunk_grid, linear_coord};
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
fn golden_chunk_grid_matches_cpp() {
    let json = read_golden("client/chunk_grid.json");
    let mut checks = 0usize;

    let gg = case_lines(&json, "grid");
    for (i, d) in [64.0f32, 160.0, 400.0, 512.0].iter().enumerate() {
        let g = chunk_grid(*d);
        let got = format!("{}:{}:{}:{}", g.x_chunks, g.y_chunks, g.z_chunks, g.length);
        assert_eq!(sfield(gg[i], "args"), got, "grid {i}");
        checks += 1;
    }

    let gc = case_lines(&json, "coord");
    let g = chunk_grid(160.0);
    for (i, (x, y, z)) in [(0i32, 0i32, 0i32), (1, 2, 3), (5, 7, 10), (10, 7, 10)]
        .iter()
        .enumerate()
    {
        assert_eq!(
            sfield(gc[i], "args"),
            linear_coord(&g, *x, *y, *z).to_string(),
            "coord {i}"
        );
        checks += 1;
    }

    assert!(checks >= 8, "检查点过少: {checks}");
}
