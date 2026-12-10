//! 玩家动画对拍（PORT-CLIENT-117，L0）。
use mc_client::player_anim::{hand_icon, walk_interpolate, walk_targets};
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
fn golden_player_anim_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("client/player_anim.json");
    let mut checks = 0usize;

    const BOW: i32 = 500;
    let gi = case_lines(&json, "icon");
    let cases = [
        (BOW, true, 0i32),
        (BOW, true, 1),
        (BOW, true, 13),
        (BOW, true, 14),
        (BOW, true, 17),
        (BOW, true, 18),
        (BOW, true, 19),
        (300, true, 19),
        (BOW, false, 19),
    ];
    for (i, (id, active, held)) in cases.iter().enumerate() {
        let got = hand_icon(100, *id, BOW, *active, *held);
        assert_eq!(sfield(gi[i], "args"), got.to_string(), "icon {i}");
        checks += 1;
    }

    let gt = case_lines(&json, "targets");
    let wcases = [
        (0.05f32, 0.0f32, 0.05f32, true, 20i32),
        (0.1, 0.0, 0.1, true, 20),
        (0.5, 0.0, 0.5, true, 20),
        (0.5, 0.0, 0.5, false, 20),
        (0.0, -0.5, 0.0, true, 20),
        (0.0, -0.5, 0.0, false, 20),
    ];
    for (i, (xd, yd, zd, ground, hp)) in wcases.iter().enumerate() {
        let t = walk_targets(*xd, *yd, *zd, *ground, *hp);
        let got = format!("{}:{}", bits(t.target_bob), bits(t.target_tilt));
        assert_eq!(sfield(gt[i], "args"), got, "targets {i}");
        checks += 1;
    }

    let gl = case_lines(&json, "lerp");
    let t = walk_targets(0.0, 0.0, 0.0, true, 20);
    let tf = mc_client::player_anim::WalkBob {
        target_bob: 0.1,
        target_tilt: 5.0,
    };
    let (nb, nt) = walk_interpolate(0.04, 2.0, &tf);
    let _ = t;
    assert_eq!(
        sfield(gl[0], "args"),
        format!("{}:{}", bits(nb), bits(nt)),
        "lerp"
    );
    checks += 1;

    assert!(checks >= 16, "检查点过少: {checks}");
}
