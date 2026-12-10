//! 手持物品变换对拍（PORT-CLIENT-075，L0）。
use mc_client::hand_transform::{
    eat_drink_progress, fixed_rotations, fixed_translate, swing_params, swing_translate,
};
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
fn golden_hand_transform_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("client/hand_transform.json");
    let mut checks = 0usize;

    // 摆动参数
    let gs = case_lines(&json, "swing");
    let p = swing_params(0.25, false);
    let got = format!(
        "{}:{}:{}:{}:{}",
        bits(p.swing),
        bits(p.sqrt_swing),
        bits(p.swing3),
        bits(p.swing1),
        bits(p.swing2)
    );
    assert_eq!(sfield(gs[0], "args"), got, "swing 0");
    let p0 = swing_params(0.25, true);
    let got0 = format!(
        "{}:{}:{}:{}:{}",
        bits(p0.swing),
        bits(p0.sqrt_swing),
        bits(p0.swing3),
        bits(p0.swing1),
        bits(p0.swing2)
    );
    assert_eq!(sfield(gs[1], "args"), got0, "swing 1");
    checks += 2;

    // 摆动平移
    let gst = case_lines(&json, "strans");
    let (tx, ty, tz) = swing_translate(&p);
    assert_eq!(
        sfield(gst[0], "args"),
        format!("{}:{}:{}", bits(tx), bits(ty), bits(tz)),
        "strans"
    );
    checks += 1;

    // 固定平移
    let gft = case_lines(&json, "ftrans");
    for (i, h) in [0.5f32, 1.0].iter().enumerate() {
        let (x, y, z) = fixed_translate(*h);
        assert_eq!(
            sfield(gft[i], "args"),
            format!("{}:{}:{}", bits(x), bits(y), bits(z)),
            "ftrans {i}"
        );
        checks += 1;
    }

    // 固定旋转
    let gfr = case_lines(&json, "frot");
    let rot = fixed_rotations(&p);
    let got = format!(
        "{}:{}:{}:{}",
        bits(rot[0]),
        bits(rot[1]),
        bits(rot[2]),
        bits(rot[3])
    );
    assert_eq!(sfield(gfr[0], "args"), got, "frot");
    checks += 1;

    // 吃/喝
    let ge = case_lines(&json, "eatdrink");
    let (t, is, iss) = eat_drink_progress(10.0, 0.5, 20.0);
    assert_eq!(
        sfield(ge[0], "args"),
        format!("{}:{}:{}", bits(t), bits(is), bits(iss)),
        "eatdrink"
    );
    checks += 1;

    assert!(checks >= 7, "检查点过少: {checks}");
}
