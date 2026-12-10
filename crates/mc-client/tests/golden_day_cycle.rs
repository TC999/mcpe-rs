//! 日循环对拍（PORT-CLIENT-100，L0）。
use mc_client::day_cycle::{cloud_color, fog_color_dimension, sky_color, time_of_day};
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
fn rgb(t: (f32, f32, f32)) -> String {
    format!("{}:{}:{}", bits(t.0), bits(t.1), bits(t.2))
}

#[test]
fn golden_day_cycle_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("client/day_cycle.json");
    let mut checks = 0usize;

    let gt = case_lines(&json, "td");
    for (i, t) in [0i64, 4800, 9600, 14400].iter().enumerate() {
        assert_eq!(sfield(gt[i], "args"), bits(time_of_day(*t, 0.5)), "td {i}");
        checks += 1;
    }

    let gs = case_lines(&json, "sky");
    let gc = case_lines(&json, "cloud");
    let gf = case_lines(&json, "fogdim");
    for (i, td) in [0.0f32, 0.25, 0.5].iter().enumerate() {
        assert_eq!(sfield(gs[i], "args"), rgb(sky_color(*td)), "sky {i}");
        assert_eq!(sfield(gc[i], "args"), rgb(cloud_color(*td)), "cloud {i}");
        assert_eq!(
            sfield(gf[i], "args"),
            rgb(fog_color_dimension(*td)),
            "fogdim {i}"
        );
        checks += 3;
    }

    assert!(checks >= 13, "检查点过少: {checks}");
}
