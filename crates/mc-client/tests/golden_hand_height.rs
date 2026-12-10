//! 手持物品高度对拍（PORT-CLIENT-073，L0）。
use mc_client::hand_height::HandHeight;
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
fn golden_hand_height_matches_cpp() {
    let json = read_golden("client/hand_height.json");
    let mut checks = 0usize;

    let gt = case_lines(&json, "tick");
    let mut h = HandHeight::default();
    for (i, line) in gt.iter().enumerate().take(4) {
        h.tick();
        let got = format!("{}:{}", bits(h.o_height), bits(h.height));
        assert_eq!(sfield(line, "args"), got, "tick {i}");
        checks += 1;
    }

    // 回落
    let mut h2 = HandHeight {
        height: 1.5,
        o_height: 0.0,
    };
    h2.tick();
    assert_eq!(
        sfield(gt[4], "args"),
        format!("{}:{}", bits(h2.o_height), bits(h2.height)),
        "tick 4"
    );
    checks += 1;

    let gr = case_lines(&json, "reset");
    let mut h3 = HandHeight {
        height: 0.7,
        o_height: 0.0,
    };
    h3.reset();
    assert_eq!(sfield(gr[0], "args"), bits(h3.height), "reset");
    checks += 1;

    assert!(checks >= 6, "检查点过少: {checks}");
}
