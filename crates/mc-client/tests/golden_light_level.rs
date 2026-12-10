//! 亮度计算对拍（PORT-CLIENT-113，L0）。
use mc_client::light_level::{brightness_ramp_table, is_day, propagate_max, raw_brightness_edge};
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
fn golden_light_level_matches_cpp() {
    let json = read_golden("client/light_level.json");
    let mut checks = 0usize;

    let gr = case_lines(&json, "ramp");
    let table = brightness_ramp_table();
    let got = table.iter().map(|v| bits(*v)).collect::<Vec<_>>().join(":");
    assert_eq!(sfield(gr[0], "args"), got, "ramp");
    checks += 1;

    let gp = case_lines(&json, "propagate");
    let cases = [
        (10i32, 5, 8, 3, 2),
        (2, 12, 5, 3, 4),
        (1, 2, 3, 14, 5),
        (1, 2, 3, 4, 15),
        (1, 2, 15, 3, 4),
    ];
    for (i, (up, xp, xm, zp, zm)) in cases.iter().enumerate() {
        assert_eq!(
            sfield(gp[i], "args"),
            propagate_max(*up, *xp, *xm, *zp, *zm).to_string(),
            "propagate {i}"
        );
        checks += 1;
    }

    let ge = case_lines(&json, "edge");
    let ecases = [
        (-1i32, 0i32),
        (0, 0),
        (127, 0),
        (128, 0),
        (200, 10),
        (200, 20),
    ];
    for (i, (y, sd)) in ecases.iter().enumerate() {
        let got = match raw_brightness_edge(*y, *sd) {
            Some(v) => v.to_string(),
            None => "none".to_string(),
        };
        assert_eq!(sfield(ge[i], "args"), got, "edge {i}");
        checks += 1;
    }

    let gd = case_lines(&json, "isday");
    for (i, sd) in [0i32, 3, 4, 10].iter().enumerate() {
        assert_eq!(
            sfield(gd[i], "args"),
            (is_day(*sd) as i32).to_string(),
            "isday {i}"
        );
        checks += 1;
    }

    assert!(checks >= 16, "检查点过少: {checks}");
}
