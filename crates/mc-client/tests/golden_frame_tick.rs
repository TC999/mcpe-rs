//! 帧末速度与雾距插值对拍（PORT-CLIENT-040，L0）。
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_frame_tick_cases()）。

use mc_client::frame_tick::{fog_target, lerp_fog, rotation_last, TickFogState};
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
fn golden_frame_tick_matches_cpp() {
    let json = read_golden("client/frame_tick.json");
    let mut checks = 0usize;

    // 旋转末速度
    let gr = case_lines(&json, "rot_last");
    let rot_cases: [(f32, i32); 5] = [(0.0, 1), (10.0, 2), (-10.0, 2), (1.0, 0), (0.5, 5)];
    for (i, (rot, mt)) in rot_cases.iter().enumerate() {
        let v = rotation_last(*rot, *mt);
        assert_eq!(sfield(gr[i], "args"), bits(v), "rot_last {i}");
        checks += 1;
    }

    // 雾目标与插值
    let gf = case_lines(&json, "fog");
    let fog_cases: [(f32, i32, f32); 4] =
        [(1.0, 2, 0.5), (0.3, 0, 0.1), (1.0, 3, 0.0), (0.8, 1, 0.9)];
    for (i, (brr, vd, fb)) in fog_cases.iter().enumerate() {
        let target = fog_target(*brr, *vd);
        let new = lerp_fog(*fb, target);
        assert_eq!(
            sfield(gf[i], "args"),
            format!("{}:{}", bits(target), bits(new)),
            "fog {i}"
        );
        checks += 1;
    }

    // 旧值保存
    let gs = case_lines(&json, "save");
    let mut st = TickFogState {
        fog_br: 0.5,
        third_distance: 1.0,
        third_rotation: 2.0,
        third_tilt: 3.0,
        fov_offset: 4.0,
        camera_roll: 5.0,
        ..TickFogState::default()
    };
    st.tick_fog(1.0, 2);
    let got = format!(
        "{},{},{},{},{},{}|{}",
        bits(st.fog_br_o),
        bits(st.third_distance_o),
        bits(st.third_rotation_o),
        bits(st.third_tilt_o),
        bits(st.fov_offset_o),
        bits(st.camera_roll_o),
        bits(st.fog_br)
    );
    assert_eq!(sfield(gs[0], "args"), got, "save");
    checks += 1;

    assert!(checks >= 10, "检查点过少: {checks}");
}
