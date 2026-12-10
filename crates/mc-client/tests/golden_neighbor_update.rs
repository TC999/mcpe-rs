//! 方块更新传播对拍（PORT-CLIENT-112，L0）。
use mc_client::neighbor_update::{neighbor_positions, neighbor_update_enabled, normalize_y_range};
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
fn golden_neighbor_update_matches_cpp() {
    let json = read_golden("client/neighbor_update.json");
    let mut checks = 0usize;

    let gn = case_lines(&json, "neighbors");
    for (i, (x, y, z)) in [(0i32, 64i32, 0i32), (10, 5, -3), (-1, 0, 1)]
        .iter()
        .enumerate()
    {
        let pos = neighbor_positions(*x, *y, *z);
        let got = pos
            .iter()
            .map(|p| format!("{},{},{}", p.0, p.1, p.2))
            .collect::<Vec<_>>()
            .join("|");
        assert_eq!(sfield(gn[i], "args"), got, "neighbors {i}");
        checks += 1;
    }

    let gr = case_lines(&json, "range");
    for (i, (y0, y1)) in [(0i32, 10i32), (10, 0), (5, 5), (-3, 2)].iter().enumerate() {
        let (a, b) = normalize_y_range(*y0, *y1);
        assert_eq!(sfield(gr[i], "args"), format!("{a}:{b}"), "range {i}");
        checks += 1;
    }

    let ge = case_lines(&json, "enabled");
    for (i, (nn, cs)) in [(false, false), (true, false), (false, true), (true, true)]
        .iter()
        .enumerate()
    {
        assert_eq!(
            sfield(ge[i], "args"),
            (neighbor_update_enabled(*nn, *cs) as i32).to_string(),
            "enabled {i}"
        );
        checks += 1;
    }

    assert!(checks >= 11, "检查点过少: {checks}");
}
