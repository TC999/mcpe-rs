//! 液体流动对拍（PORT-CLIENT-065，L0）。
use mc_client::liquid_flow::liquid_flow;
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
fn golden_liquid_flow_matches_cpp() {
    let json = read_golden("client/liquid_flow.json");
    let mut checks = 0usize;

    let gf = case_lines(&json, "flow");

    // 案例 1
    let (x, y, z) = liquid_flow(
        8,
        [-1, -1, 5, -1],
        [None, None, None, None],
        [false; 4],
        false,
        false,
    );
    assert_eq!(
        sfield(gf[0], "args"),
        format!("{}:{}:{}", bits(x), bits(y), bits(z)),
        "flow 0"
    );
    checks += 1;

    // 案例 2
    let (x, y, z) = liquid_flow(
        8,
        [-1, -1, -1, -1],
        [Some(10), Some(11), None, None],
        [false; 4],
        false,
        false,
    );
    assert_eq!(
        sfield(gf[1], "args"),
        format!("{}:{}:{}", bits(x), bits(y), bits(z)),
        "flow 1"
    );
    checks += 1;

    // 案例 3
    let (x, y, z) = liquid_flow(8, [5, 5, 4, 5], [None; 4], [false; 4], true, true);
    assert_eq!(
        sfield(gf[2], "args"),
        format!("{}:{}:{}", bits(x), bits(y), bits(z)),
        "flow 2"
    );
    checks += 1;

    // 案例 4
    let (x, y, z) = liquid_flow(8, [-1, -1, -1, -1], [None; 4], [true; 4], false, false);
    assert_eq!(
        sfield(gf[3], "args"),
        format!("{}:{}:{}", bits(x), bits(y), bits(z)),
        "flow 3"
    );
    checks += 1;

    assert!(checks >= 4, "检查点过少: {checks}");
}
