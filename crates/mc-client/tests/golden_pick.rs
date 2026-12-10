//! 拾取判定对拍（PORT-CLIENT-006，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_pick_cases()，
//! AABB/Vec3/HitResult 直接用真实源码）。

use mc_client::pick::{resolve_pick, PickEntity, PickInput};
use mc_world::phys::vec3::Vec3;
use mc_world::phys::AABB;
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

fn base_input() -> PickInput {
    PickInput {
        creative: false,
        pick_range: 4.5,
        is_hit: false,
        hit_pos: Vec3::new(0.0, 0.0, 0.0),
        pick_direction: Vec3::new(0.0, 0.0, -1.0),
        from: Vec3::new(10.0, 64.0, -3.0),
        player_bb: AABB::new(9.7, 64.0, -3.3, 10.3, 65.8, -2.7),
        entities: Vec::new(),
        is_picking: true,
        down_hit: None,
    }
}

fn result_str(inp: &PickInput) -> String {
    let r = resolve_pick(inp);
    format!(
        "{},{}:{},{},{}:{},{},{}:{}:{}:{}:{}",
        bits(r.range),
        bits(r.dist),
        bits(r.pv.x),
        bits(r.pv.y),
        bits(r.pv.z),
        bits(r.to.x),
        bits(r.to.y),
        bits(r.to.z),
        r.entity.map(|v| v as i32).unwrap_or(-1),
        r.indirect as i32,
        r.face,
        r.has_hit as i32
    )
}

fn check(json: &str, case: &str, inp: &PickInput, checks: &mut usize) {
    let g = case_lines(json, case);
    assert_eq!(g.len(), 1, "case {case}: 记录数");
    assert_eq!(sfield(g[0], "args"), result_str(inp), "case {case}");
    *checks += 1;
}

#[test]
fn golden_pick_matches_cpp() {
    let json = read_golden("client/pick.json");
    let mut checks = 0usize;

    let inp = base_input();
    check(&json, "plain", &inp, &mut checks);

    let mut look = base_input();
    look.pick_direction = Vec3::new(0.0, -1.0, 0.0);
    check(&json, "look_down_no_hit", &look, &mut checks);

    let mut hx = base_input();
    hx.pick_direction = Vec3::new(0.2, -0.95, -0.1);
    hx.down_hit = Some(Vec3::new(10.0, 63.0, -3.0));
    check(&json, "look_down_hit_x", &hx, &mut checks);

    let mut hz = hx.clone();
    hz.pick_direction = Vec3::new(0.1, -0.95, -0.2);
    check(&json, "look_down_hit_z", &hz, &mut checks);

    let mut hn = hx.clone();
    hn.pick_direction = Vec3::new(-0.3, -0.9, 0.05);
    check(&json, "look_down_hit_neg", &hn, &mut checks);

    let mut creative = base_input();
    creative.creative = true;
    creative.is_hit = true;
    creative.hit_pos = Vec3::new(10.0, 64.0, 2.0);
    creative.pick_direction = Vec3::new(0.0, 0.0, 1.0);
    check(&json, "creative_hit", &creative, &mut checks);

    let mut survival = base_input();
    survival.is_hit = true;
    survival.hit_pos = Vec3::new(10.0, 64.0, 2.0);
    survival.pick_direction = Vec3::new(0.0, 0.0, 1.0);
    check(&json, "survival_hit_far", &survival, &mut checks);

    let mut contains = base_input();
    contains.entities = vec![
        PickEntity {
            id: 7,
            bb: AABB::new(9.8, 63.5, -3.2, 10.2, 64.5, -2.8),
            pick_radius: 0.0,
            pickable: true,
        },
        PickEntity {
            id: 8,
            bb: AABB::new(10.0, 64.0, -1.0, 11.0, 65.0, 0.0),
            pick_radius: 0.2,
            pickable: true,
        },
        PickEntity {
            id: 9,
            bb: AABB::new(10.0, 64.0, -1.0, 11.0, 65.0, 0.0),
            pick_radius: 0.2,
            pickable: false,
        },
    ];
    check(&json, "entity_contains", &contains, &mut checks);

    let mut nearest = base_input();
    nearest.entities = vec![
        PickEntity {
            id: 3,
            bb: AABB::new(10.0, 64.0, 1.0, 11.0, 65.0, 2.0),
            pick_radius: 0.1,
            pickable: true,
        },
        PickEntity {
            id: 4,
            bb: AABB::new(10.0, 64.0, 0.0, 11.0, 65.0, 1.0),
            pick_radius: 0.1,
            pickable: true,
        },
    ];
    nearest.pick_direction = Vec3::new(0.0, 0.0, 1.0);
    check(&json, "entity_nearest", &nearest, &mut checks);

    // 生存 dist=3.5（截断到 3）
    let mut mid = base_input();
    mid.is_hit = true;
    mid.hit_pos = Vec3::new(10.0, 64.0, 0.5);
    mid.pick_direction = Vec3::new(0.0, 0.0, 1.0);
    check(&json, "survival_hit_mid", &mid, &mut checks);

    // 低头 y=-0.6（未达阈值）
    let mut weak = base_input();
    weak.pick_direction = Vec3::new(0.0, -0.6, -0.8);
    weak.down_hit = Some(Vec3::new(10.0, 63.0, -3.0));
    check(&json, "look_down_weak", &weak, &mut checks);

    // 唯一实体不可拾取
    let mut unpick = base_input();
    unpick.entities = vec![PickEntity {
        id: 5,
        bb: AABB::new(10.0, 64.0, 0.0, 11.0, 65.0, 1.0),
        pick_radius: 0.1,
        pickable: false,
    }];
    unpick.pick_direction = Vec3::new(0.0, 0.0, 1.0);
    check(&json, "only_unpickable", &unpick, &mut checks);

    // 创造射程下两个裁剪命中
    let mut two = base_input();
    two.creative = true;
    two.pick_direction = Vec3::new(0.0, 0.0, 1.0);
    two.entities = vec![
        PickEntity {
            id: 3,
            bb: AABB::new(10.0, 64.0, 1.0, 11.0, 65.0, 2.0),
            pick_radius: 0.1,
            pickable: true,
        },
        PickEntity {
            id: 4,
            bb: AABB::new(10.0, 64.0, 0.0, 11.0, 65.0, 1.0),
            pick_radius: 0.1,
            pickable: true,
        },
    ];
    check(&json, "entity_nearest_creative", &two, &mut checks);

    // 包含起点的实体排在最后
    let mut last = base_input();
    last.creative = true;
    last.pick_direction = Vec3::new(0.0, 0.0, 1.0);
    last.entities = vec![
        PickEntity {
            id: 4,
            bb: AABB::new(10.0, 64.0, 0.0, 11.0, 65.0, 1.0),
            pick_radius: 0.1,
            pickable: true,
        },
        PickEntity {
            id: 6,
            bb: AABB::new(-100.0, -100.0, -100.0, 100.0, 100.0, 100.0),
            pick_radius: 0.0,
            pickable: true,
        },
    ];
    check(&json, "entity_contains_last", &last, &mut checks);

    assert!(checks >= 14, "检查点过少: {checks}");
    let _ = inp;
}

#[test]
fn survival_clamps_to_three() {
    let mut inp = base_input();
    inp.is_hit = true;
    inp.hit_pos = Vec3::new(10.0, 64.0, 2.0);
    let r = resolve_pick(&inp);
    assert_eq!(bits(r.dist), bits(3.0));
    assert_eq!(bits(r.range), bits(3.0));
}
