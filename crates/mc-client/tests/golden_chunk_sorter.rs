//! 区块排序器对拍（PORT-CLIENT-102，L0）。
use mc_client::chunk_sorter::{dirty_less, distance_less, SortChunk};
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
fn c(id: i32, vis: bool, y: i32, d: f32) -> SortChunk {
    SortChunk {
        id,
        visible: vis,
        y,
        distance_sqr: d,
    }
}

#[test]
fn golden_chunk_sorter_matches_cpp() {
    let json = read_golden("client/chunk_sorter.json");
    let mut checks = 0usize;

    let gd = case_lines(&json, "dirty");
    let dpairs = [
        (c(1, true, 64, 10.0), c(2, false, 64, 5.0)),
        (c(1, false, 64, 10.0), c(2, true, 64, 5.0)),
        (c(1, true, 64, 10.0), c(2, true, 64, 5.0)),
        (c(1, true, 64, 5.0), c(2, true, 64, 10.0)),
        (c(5, true, 64, 10.0), c(3, true, 64, 10.0)),
        (c(3, true, 64, 10.0), c(5, true, 64, 10.0)),
    ];
    for (i, (a, b)) in dpairs.iter().enumerate() {
        assert_eq!(
            sfield(gd[i], "args"),
            (dirty_less(a, b) as i32).to_string(),
            "dirty {i}"
        );
        checks += 1;
    }

    let gx = case_lines(&json, "dist");
    let xpairs = [
        (c(1, true, 64, 100.0), c(2, true, 64, 200.0)),
        (c(1, true, 32, 2000.0), c(2, true, 64, 200.0)),
        (c(1, true, 64, 2000.0), c(2, true, 32, 200.0)),
        (c(1, true, 32, 900.0), c(2, true, 32, 1000.0)),
        (c(1, true, 32, 1100.0), c(2, true, 32, 1000.0)),
        (c(1, true, 32, 1024.0), c(2, true, 32, 1100.0)),
        (c(1, true, 32, 1100.0), c(2, true, 64, 10500.0)),
        (c(1, true, 32, 1024.0), c(2, true, 64, 1050.0)),
        (c(1, true, 64, 2000.0), c(2, true, 32, 1100.0)),
    ];
    for (i, (a, b)) in xpairs.iter().enumerate() {
        assert_eq!(
            sfield(gx[i], "args"),
            (distance_less(a, b) as i32).to_string(),
            "dist {i}"
        );
        checks += 1;
    }

    assert!(checks >= 15, "检查点过少: {checks}");
}
