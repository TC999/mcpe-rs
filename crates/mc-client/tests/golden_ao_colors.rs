//! AO 四角颜色对拍（PORT-CLIENT-092，L0）。
use mc_client::ao_colors::{ao_colors, avg4, flat_ll};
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
fn golden_ao_colors_matches_cpp() {
    let json = read_golden("client/ao_colors.json");
    let mut checks = 0usize;

    let ga = case_lines(&json, "avg");
    let quads = [
        [0.2f32, 0.4, 0.6, 0.8],
        [1.0, 1.0, 0.0, 0.0],
        [0.5, 0.5, 0.5, 0.5],
    ];
    for (i, q) in quads.iter().enumerate() {
        assert_eq!(
            sfield(ga[i], "args"),
            bits(avg4(q[0], q[1], q[2], q[3])),
            "avg {i}"
        );
        checks += 1;
    }

    let gn = case_lines(&json, "nocolor");
    let ll = [0.2f32, 0.4, 0.6, 0.8];
    let c = ao_colors(None, 0.5, ll);
    let got = format!(
        "{}:{}:{}:{}",
        bits(c.r[0]),
        bits(c.r[1]),
        bits(c.r[2]),
        bits(c.r[3])
    );
    assert_eq!(sfield(gn[0], "args"), got, "nocolor");
    checks += 1;

    let gt = case_lines(&json, "tinted");
    let ll2 = [0.9f32, 0.7, 0.5, 0.3];
    let c2 = ao_colors(Some((0.8, 0.6, 0.4)), 1.0, ll2);
    let got2 = format!(
        "{}:{}:{}:{}|{}:{}:{}:{}|{}:{}:{}:{}",
        bits(c2.r[0]),
        bits(c2.r[1]),
        bits(c2.r[2]),
        bits(c2.r[3]),
        bits(c2.g[0]),
        bits(c2.g[1]),
        bits(c2.g[2]),
        bits(c2.g[3]),
        bits(c2.b[0]),
        bits(c2.b[1]),
        bits(c2.b[2]),
        bits(c2.b[3])
    );
    assert_eq!(sfield(gt[0], "args"), got2, "tinted");
    checks += 1;

    let gflat = case_lines(&json, "flat");
    let f = flat_ll(0.7);
    let got3 = format!(
        "{}:{}:{}:{}",
        bits(f[0]),
        bits(f[1]),
        bits(f[2]),
        bits(f[3])
    );
    assert_eq!(sfield(gflat[0], "args"), got3, "flat");
    checks += 1;

    assert!(checks >= 6, "检查点过少: {checks}");
}
