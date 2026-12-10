//! 实体渲染调度对拍（PORT-RENDER-018，L1）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_entity_render_cases()，
//! 复刻 EntityRenderDispatcher / MobRenderer / HumanoidMobRenderer 的变换与绘制顺序）。

use mc_render::entity_model::{
    ChickenModel, CreeperModel, HumanoidModel, PigModel, QuadrupedModel,
};
use mc_render::entity_render::{
    render_mob, renderer_registered, Dispatcher, EntityView, RenderableModel,
};
use mc_render::transform::{Op, TransformStack};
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

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn sfield<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": \"");
    let start = line.find(&pat).unwrap_or_else(|| panic!("缺少字段 {key}")) + pat.len();
    let rest = &line[start..];
    let end = rest.find('"').expect("字段无终止引号");
    &rest[..end]
}

fn ifield(line: &str, key: &str) -> i32 {
    let pat = format!("\"{key}\": ");
    let start = line.find(&pat).unwrap_or_else(|| panic!("缺少字段 {key}")) + pat.len();
    let rest = &line[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end].trim().parse().expect("字段不是整数")
}

fn sfield_opt<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\": \"");
    let start = line.find(&pat)? + pat.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn op_parts(op: &Op) -> (&'static str, String) {
    let csv3 = |v: [f32; 3]| format!("{},{},{}", bits(v[0]), bits(v[1]), bits(v[2]));
    let csv4 = |v: [f32; 4]| {
        format!(
            "{},{},{},{}",
            bits(v[0]),
            bits(v[1]),
            bits(v[2]),
            bits(v[3])
        )
    };
    let mat = |m: &[f32; 16]| m.iter().map(|v| bits(*v)).collect::<Vec<_>>().join(",");
    match op {
        Op::Push => ("push", String::new()),
        Op::Pop => ("pop", String::new()),
        Op::Translate(v) => ("translate", csv3(*v)),
        Op::Rotate(v) => ("rotate", csv4(*v)),
        Op::Scale(v) => ("scale", csv3(*v)),
        Op::Color(v) => ("color", csv4(*v)),
        Op::RenderItem => ("renderItem", String::new()),
        Op::Draw { id, m } => ("draw", format!("{}|{}", id, mat(m))),
        Op::DrawSlow { id, m } => ("drawSlow", format!("{}|{}", id, mat(m))),
    }
}

fn base_view() -> EntityView {
    EntityView {
        x: 10.0,
        y: 64.0,
        z: -3.0,
        x_old: 9.0,
        y_old: 64.0,
        z_old: -2.0,
        y_rot: 45.0,
        y_rot_o: 30.0,
        x_rot: 10.0,
        x_rot_o: 0.0,
        y_body_rot: 40.0,
        y_body_rot_o: 25.0,
        height_offset: 1.62,
        walk_anim_speed: 0.9,
        walk_anim_speed_o: 0.7,
        walk_anim_pos: 2.5,
        tick_count: 120,
        death_time: 0,
        hurt_time: 0,
        attack_anim: 0.3,
        o_attack_anim: 0.1,
        is_baby: false,
        is_sneaking: false,
        has_carried_item: false,
        brightness: 0.75,
        renderer_id: 11,
    }
}

/// C++ mrender_simple：插值 + 颜色 + 无 offset 的 body。
fn simple(e: &EntityView, model: &mut dyn RenderableModel, a: f32, stack: &mut TransformStack) {
    let x = e.x_old + (e.x - e.x_old) * a;
    let y = e.y_old + (e.y - e.y_old) * a;
    let z = e.z_old + (e.z - e.z_old) * a;
    stack.color(e.brightness, e.brightness, e.brightness, 1.0);
    render_mob(e, model, false, x, y, z, a, stack);
}

fn run_trace_case(
    json: &str,
    case: &str,
    checks: &mut usize,
    run: impl FnOnce(&mut TransformStack),
) {
    let g: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect();
    assert!(!g.is_empty(), "case {case} 无 golden");

    let mut stack = TransformStack::new();
    run(&mut stack);
    let trace = stack.trace();

    assert_eq!(trace.len(), g.len(), "case {case}: 操作数");
    for (k, op) in trace.iter().enumerate() {
        let (name, args) = op_parts(op);
        let line = g[k];
        assert_eq!(ifield(line, "i"), k as i32, "case {case} #{k}: i");
        assert_eq!(sfield(line, "op"), name, "case {case} #{k}: op");
        assert_eq!(sfield(line, "args"), args, "case {case} #{k}: args");
        *checks += 1;
    }
}

fn state_case<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield_opt(l, "case") == Some(case))
        .collect()
}

#[test]
fn golden_entity_render_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/entity_render.json");
    let mut checks = 0usize;

    let base = base_view();
    let disp = Dispatcher {
        x_off: 0.5,
        y_off: 64.25,
        z_off: -3.75,
        ..Dispatcher::default()
    };

    run_trace_case(&json, "zombie_walk", &mut checks, |s| {
        let mut m = HumanoidModel::new(0.0, 0.0);
        disp.render(&base, 0.5, true, &mut m, s);
    });

    let mut hurt = base;
    hurt.hurt_time = 5;
    run_trace_case(&json, "zombie_hurt", &mut checks, |s| {
        let mut m = HumanoidModel::new(0.0, 0.0);
        disp.render(&hurt, 0.5, true, &mut m, s);
    });

    let mut sneak = base;
    sneak.is_sneaking = true;
    sneak.has_carried_item = true;
    run_trace_case(&json, "humanoid_sneak_item", &mut checks, |s| {
        let mut m = HumanoidModel::new(0.0, 0.0);
        disp.render(&sneak, 0.5, true, &mut m, s);
    });

    let mut baby = base;
    baby.is_baby = true;
    run_trace_case(&json, "pig_baby", &mut checks, |s| {
        let mut m = PigModel::new(0.0);
        simple(&baby, &mut m, 0.5, s);
    });

    run_trace_case(&json, "quadruped_walk", &mut checks, |s| {
        let mut m = QuadrupedModel::new(12, 0.0);
        simple(&base, &mut m, 0.5, s);
    });

    let mut dead = base;
    dead.death_time = 12;
    run_trace_case(&json, "quadruped_death", &mut checks, |s| {
        let mut m = QuadrupedModel::new(12, 0.0);
        simple(&dead, &mut m, 0.5, s);
    });

    run_trace_case(&json, "chicken_idle", &mut checks, |s| {
        let mut m = ChickenModel::new();
        simple(&base, &mut m, 0.5, s);
    });

    run_trace_case(&json, "creeper_idle", &mut checks, |s| {
        let mut m = CreeperModel::new(0.0);
        simple(&base, &mut m, 0.5, s);
    });

    let g = state_case(&json, "prepare");
    assert_eq!(g.len(), 1);
    let mut d = Dispatcher::default();
    d.prepare(&base, 0.25);
    let expect = format!(
        "{},{},{},{},{}",
        bits(d.player_rot_y),
        bits(d.player_rot_x),
        bits(d.x_player),
        bits(d.y_player),
        bits(d.z_player)
    );
    assert_eq!(sfield(g[0], "args"), expect, "prepare 插值");
    checks += 1;

    let g = state_case(&json, "distance");
    assert_eq!(g.len(), 3);
    let samples = [
        (10.0f32, 64.0f32, -3.0f32),
        (0.0, 0.0, 0.0),
        (-5.5, 70.25, 12.0),
    ];
    let d = Dispatcher {
        x_player: 9.75,
        y_player: 64.0,
        z_player: -2.25,
        ..Dispatcher::default()
    };
    for (i, (x, y, z)) in samples.iter().enumerate() {
        assert_eq!(
            sfield(g[i], "args"),
            bits(d.distance_to_sqr(*x, *y, *z)),
            "distance {i}"
        );
        checks += 1;
    }

    let g = state_case(&json, "renderer_map");
    assert_eq!(g.len(), 21);
    for (i, line) in g.iter().enumerate() {
        let expect = if renderer_registered(i as i32) {
            "1"
        } else {
            "0"
        };
        assert_eq!(sfield(line, "args"), expect, "renderer_map {i}");
        checks += 1;
    }

    assert!(checks > 300, "检查点过少: {checks}");
}

#[test]
fn attack_anim_wraps_negative_diff() {
    let mut e = base_view();
    e.attack_anim = 0.1;
    e.o_attack_anim = 0.9;
    let v = e.get_attack_anim(0.5);
    assert!((v - 1.0).abs() < 1e-6, "got {v}");
}
