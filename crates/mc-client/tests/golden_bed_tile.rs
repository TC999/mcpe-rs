//! 床位解码对拍（PORT-CLIENT-097，L0）。
use mc_client::bed_tile::{bed_direction, can_stop_sleeping, head_position, is_head_piece};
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
fn golden_bed_tile_matches_cpp() {
    let json = read_golden("client/bed_tile.json");
    let mut checks = 0usize;

    let gs = case_lines(&json, "state");
    for (i, data) in [0i32, 1, 2, 3, 8, 9, 10, 11, 4].iter().enumerate() {
        let got = format!("{}:{}", is_head_piece(*data) as i32, bed_direction(*data));
        assert_eq!(sfield(gs[i], "args"), got, "state {i}");
        checks += 1;
    }

    let gh = case_lines(&json, "head");
    for (i, data) in [0i32, 1, 8, 2, 3, 4].iter().enumerate() {
        let (x, y, z) = head_position(*data, 5, 60, 7);
        assert_eq!(sfield(gh[i], "args"), format!("{x}:{y}:{z}"), "head {i}");
        checks += 1;
    }

    let gsl = case_lines(&json, "sleep");
    let cases = [
        ((5i32, 60i32, 7i32), (5i32, 60i32, 7i32)),
        ((5, 60, 7), (5, 60, 9)),
        ((5, 60, 7), (5, 60, 10)),
        ((5, 60, 7), (7, 62, 9)),
        ((5, 60, 7), (6, 60, 7)),
    ];
    for (i, (bed, player)) in cases.iter().enumerate() {
        assert_eq!(
            sfield(gsl[i], "args"),
            (can_stop_sleeping(*bed, *player) as i32).to_string(),
            "sleep {i}"
        );
        checks += 1;
    }

    assert!(checks >= 17, "检查点过少: {checks}");
}
