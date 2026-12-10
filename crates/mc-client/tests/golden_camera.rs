//! 相机对拍（PORT-CLIENT-005，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_camera_cases()）。

use mc_client::camera::{bob_hurt, bob_view, get_fov, move_camera_first_person, CameraEntity};
use mc_render::transform::TransformStack;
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

fn base_camera() -> CameraEntity {
    CameraEntity {
        x: 10.0,
        y: 64.0,
        z: -3.0,
        xo: 9.5,
        yo: 63.9,
        zo: -2.75,
        height_offset: 1.62,
        y_rot: 45.0,
        y_rot_o: 30.0,
        x_rot: 10.0,
        x_rot_o: 0.0,
        health: 20,
        death_time: 0,
        hurt_time: 0,
        hurt_duration: 10,
        hurt_dir: 0.0,
        walk_dist: 12.5,
        walk_dist_o: 11.75,
        bob: 0.8,
        o_bob: 0.5,
        tilt: 0.1,
        o_tilt: -0.05,
    }
}

fn trace_args(stack: &TransformStack) -> Vec<String> {
    stack
        .trace()
        .iter()
        .map(|op| {
            let v3 = |v: [f32; 3]| format!("{},{},{}", bits(v[0]), bits(v[1]), bits(v[2]));
            let v4 = |v: [f32; 4]| {
                format!(
                    "{},{},{},{}",
                    bits(v[0]),
                    bits(v[1]),
                    bits(v[2]),
                    bits(v[3])
                )
            };
            match op {
                mc_render::transform::Op::Push => ("push", String::new()),
                mc_render::transform::Op::Pop => ("pop", String::new()),
                mc_render::transform::Op::Translate(v) => ("translate", v3(*v)),
                mc_render::transform::Op::Rotate(v) => ("rotate", v4(*v)),
                mc_render::transform::Op::Scale(v) => ("scale", v3(*v)),
                mc_render::transform::Op::Color(v) => ("color", v4(*v)),
                mc_render::transform::Op::RenderItem => ("renderItem", String::new()),
                mc_render::transform::Op::Draw { id, m } => (
                    "draw",
                    format!(
                        "{}|{}",
                        id,
                        m.iter().map(|x| bits(*x)).collect::<Vec<_>>().join(",")
                    ),
                ),
                mc_render::transform::Op::DrawSlow { id, m } => (
                    "drawSlow",
                    format!(
                        "{}|{}",
                        id,
                        m.iter().map(|x| bits(*x)).collect::<Vec<_>>().join(",")
                    ),
                ),
            }
        })
        .map(|(op, args)| format!("{op}\u{1}{args}"))
        .collect()
}

fn check_trace(json: &str, case: &str, stack: &TransformStack, checks: &mut usize) {
    let g = case_lines(json, case);
    let got = trace_args(stack);
    assert_eq!(got.len(), g.len(), "case {case}: 操作数");
    for (i, item) in got.iter().enumerate() {
        let (op, args) = item.split_once('\u{1}').unwrap();
        assert_eq!(sfield(g[i], "op"), op, "case {case} #{i}: op");
        assert_eq!(sfield(g[i], "args"), args, "case {case} #{i}: args");
        *checks += 1;
    }
}

#[test]
fn golden_camera_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/camera.json");
    let mut checks = 0usize;

    // fov
    type FovCase = (f32, f32, f32, f32, f32, bool, bool, i32, i32);
    let fovs: [FovCase; 5] = [
        (1.0, 1.05, 0.0, 0.0, 0.5, true, false, 20, 0),
        (0.9, 1.1, 2.5, 1.0, 0.25, true, false, 20, 0),
        (1.0, 1.0, 0.0, 0.0, 0.75, false, true, 20, 0),
        (1.0, 1.0, 0.0, 0.0, 0.5, true, false, 0, 100),
        (1.2, 0.8, -1.5, 3.5, 0.9, true, true, 0, 30),
    ];
    let g = case_lines(&json, "fov");
    assert_eq!(g.len(), 5);
    for (i, c) in fovs.iter().enumerate() {
        let v = get_fov(c.0, c.1, c.2, c.3, c.4, c.5, c.6, c.7, c.8);
        assert_eq!(sfield(g[i], "args"), bits(v), "fov {i}");
        checks += 1;
    }

    let base = base_camera();

    let mut st = TransformStack::new();
    bob_view(&base, 0.5, &mut st);
    check_trace(&json, "bob_view", &st, &mut checks);

    let mut idle = base;
    idle.walk_dist = 0.0;
    idle.walk_dist_o = 0.0;
    idle.bob = 0.0;
    idle.o_bob = 0.0;
    idle.tilt = 0.0;
    idle.o_tilt = 0.0;
    let mut st = TransformStack::new();
    bob_view(&idle, 0.0, &mut st);
    check_trace(&json, "bob_view_idle", &st, &mut checks);

    let mut hurt = base;
    hurt.hurt_time = 5;
    hurt.hurt_dir = 37.5;
    let mut st = TransformStack::new();
    bob_hurt(&hurt, 0.5, &mut st);
    check_trace(&json, "bob_hurt", &st, &mut checks);

    let mut none = base;
    none.hurt_time = 0;
    let mut st = TransformStack::new();
    bob_hurt(&none, 0.5, &mut st);
    check_trace(&json, "bob_hurt_none", &st, &mut checks);

    let mut dead = base;
    dead.health = 0;
    dead.death_time = 100;
    dead.hurt_time = 3;
    dead.hurt_dir = -20.0;
    let mut st = TransformStack::new();
    bob_hurt(&dead, 0.5, &mut st);
    check_trace(&json, "bob_hurt_dead", &st, &mut checks);

    let mut st = TransformStack::new();
    move_camera_first_person(&base, 0.5, 3.5, -2.5, false, &mut st);
    check_trace(&json, "move_camera", &st, &mut checks);

    let mut st = TransformStack::new();
    move_camera_first_person(&base, 0.5, 3.5, -2.5, true, &mut st);
    check_trace(&json, "move_camera_fixed", &st, &mut checks);

    assert!(checks > 20, "检查点过少: {checks}");
}

#[test]
fn bob_view_scales_with_bob() {
    mc_core::mth::init_mth();
    let mut c = base_camera();
    c.bob = 0.0;
    c.o_bob = 0.0;
    c.tilt = 0.0;
    c.o_tilt = 0.0;
    let mut st = TransformStack::new();
    bob_view(&c, 0.0, &mut st);
    // bob=0 → 平移与旋转均为 0（仍会记录操作）
    assert_eq!(st.trace().len(), 4);
}
