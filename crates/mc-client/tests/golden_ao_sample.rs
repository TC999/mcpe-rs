//! AO 采样对拍（PORT-CLIENT-093，L0）。
use mc_client::ao_sample::{ao_corner_lights, AoInputs};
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

fn mk(t: (bool, bool, bool, bool)) -> AoInputs {
    AoInputs {
        center: 0.8,
        x_minus: 0.6,
        z_minus: 0.7,
        z_plus: 0.9,
        x_plus: 0.5,
        diag_xm_zm: 0.1,
        diag_xm_zp: 0.2,
        diag_xp_zm: 0.3,
        diag_xp_zp: 0.4,
        trans_z_minus: t.0,
        trans_z_plus: t.1,
        trans_x_minus: t.2,
        trans_x_plus: t.3,
    }
}

#[test]
fn golden_ao_sample_matches_cpp() {
    let json = read_golden("client/ao_sample.json");
    let mut checks = 0usize;

    let gc = case_lines(&json, "corners");
    let cases = [
        (false, false, false, false),
        (true, true, true, true),
        (true, false, false, true),
        (false, false, false, true),
    ];
    for (i, t) in cases.iter().enumerate() {
        let ll = ao_corner_lights(&mk(*t));
        let got = format!(
            "{}:{}:{}:{}",
            bits(ll[0]),
            bits(ll[1]),
            bits(ll[2]),
            bits(ll[3])
        );
        assert_eq!(sfield(gc[i], "args"), got, "corners {i}");
        checks += 1;
    }

    assert!(checks >= 3, "检查点过少: {checks}");
}
