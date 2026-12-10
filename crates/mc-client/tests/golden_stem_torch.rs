//! 茎秆与火把对拍（PORT-CLIENT-083，L0）。
use mc_client::stem_torch::{stem_parts, stem_y_offset, torch_uv, TORCH_HEIGHT, TORCH_RADIUS};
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
fn golden_stem_torch_matches_cpp() {
    let json = read_golden("client/stem_torch.json");
    let mut checks = 0usize;

    let gs = case_lines(&json, "stem");
    let p1 = stem_parts(-1, 0.8);
    assert_eq!(p1.len(), 1);
    assert_eq!(
        sfield(gs[0], "args"),
        format!("1:{}", bits(p1[0].height)),
        "stem 0"
    );
    let p2 = stem_parts(2, 0.8);
    assert_eq!(p2.len(), 2);
    assert_eq!(
        sfield(gs[1], "args"),
        format!("2:{}:{}", bits(p2[0].height), bits(p2[1].height)),
        "stem 1"
    );
    assert!(!p2[0].directional);
    assert!(p2[1].directional);
    checks += 2;

    let gy = case_lines(&json, "stemY");
    assert_eq!(sfield(gy[0], "args"), bits(stem_y_offset(5)), "stemY");
    checks += 1;

    let gu = case_lines(&json, "torchuv");
    let t = torch_uv(31);
    let got = format!(
        "{}:{}:{}:{}|{}:{}:{}:{}",
        bits(t.u0),
        bits(t.u1),
        bits(t.v0),
        bits(t.v1),
        bits(t.uc0),
        bits(t.vc0),
        bits(t.uc1),
        bits(t.vc1)
    );
    assert_eq!(sfield(gu[0], "args"), got, "torchuv");
    checks += 1;

    let gc = case_lines(&json, "torchconst");
    assert_eq!(
        sfield(gc[0], "args"),
        format!("{}:{}", bits(TORCH_RADIUS), bits(TORCH_HEIGHT)),
        "torchconst"
    );
    checks += 1;

    assert!(checks >= 5, "检查点过少: {checks}");
}
