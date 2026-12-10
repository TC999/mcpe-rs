//! 区块环绕对拍（PORT-CLIENT-104，L0）。
use mc_client::chunk_grid::chunk_grid;
use mc_client::chunk_resort::{fold_axis, resort_positions};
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
fn golden_chunk_resort_matches_cpp() {
    let json = read_golden("client/chunk_resort.json");
    let mut checks = 0usize;

    let gf = case_lines(&json, "fold");
    let folds = [
        (0i32, 0i32, 176i32, 88i32),
        (3, 0, 176, 88),
        (5, 176, 176, 88),
        (7, -176, 176, 88),
    ];
    for (i, (idx, center, s2, s1)) in folds.iter().enumerate() {
        assert_eq!(
            sfield(gf[i], "args"),
            fold_axis(*idx, *center, *s2, *s1).to_string(),
            "fold {i}"
        );
        checks += 1;
    }

    let gb = case_lines(&json, "bounds");
    for (i, (dist, cx)) in [(160.0f32, 176i32), (64.0, 0), (160.0, 272)]
        .iter()
        .enumerate()
    {
        let grid = chunk_grid(*dist);
        let b = resort_positions(&grid, *cx, 64, *cx);
        let got = format!(
            "{}:{}:{}:{}:{}:{}",
            b.x_min, b.x_max, b.y_min, b.y_max, b.z_min, b.z_max
        );
        assert_eq!(sfield(gb[i], "args"), got, "bounds {i}");
        checks += 1;
    }

    assert!(checks >= 7, "检查点过少: {checks}");
}
