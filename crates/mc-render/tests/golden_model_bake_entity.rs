//! 实体几何烘焙等价性（PORT-RENDER-022，L1）。
//!
//! 不引入新 golden：`bake_mob` 的变换序列与 `render_mob` 共用同一个函数体，
//! 而 `render_mob` 的操作序列已由 `render/entity_render.json`（PORT-RENDER-018）
//! 逐操作对拍。这里把「轨迹 → 逐 draw 矩阵重放」与 `bake_mob` 的输出逐位比对，
//! 从而把烘焙路径锚定到同一份 golden 语义上。

use mc_render::entity_model::{ChickenModel, CreeperModel, PigModel, QuadrupedModel, ZombieModel};
use mc_render::entity_render::{bake_mob, Dispatcher, EntityView};
use mc_render::model_bake::{modulate_color, transform_vertex};
use mc_render::tesselator::{Tesselator, Vertex};
use mc_render::transform::{Op, TransformStack};

fn ensure_mth() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(mc_core::mth::init_mth);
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

fn vbits(v: &Vertex) -> String {
    format!(
        "{}:{}:{}:{}:{}:{:08x}",
        v.x.to_bits(),
        v.y.to_bits(),
        v.z.to_bits(),
        v.u.to_bits(),
        v.v.to_bits(),
        v.color
    )
}

/// 轨迹 → 顶点：「逐 draw 取矩阵重放」。
fn replay_trace(
    e: &EntityView,
    model: &mut dyn mc_render::entity_render::RenderableModel,
    humanoid: bool,
    a: f32,
) -> Vec<Vertex> {
    let mut st = TransformStack::new();
    Dispatcher::default().render(e, a, humanoid, model, &mut st);
    let tint = [e.brightness, e.brightness, e.brightness, 1.0];
    let mut out = Vec::new();
    let parts = model.parts();
    for op in st.trace() {
        let (id, m) = match op {
            Op::Draw { id, m } | Op::DrawSlow { id, m } => (id, m),
            _ => continue,
        };
        let Some((_, part)) = parts.iter().find(|(name, _)| *name == id.as_str()) else {
            continue;
        };
        let mut t = Tesselator::new();
        for v in part.compile(&mut t, 1.0 / 16.0) {
            let mut w = transform_vertex(m, &v);
            w.color = modulate_color(tint, w.color);
            out.push(w);
        }
    }
    out
}

fn assert_case<F, G>(name: &str, humanoid: bool, mut make_trace: F, mut make_bake: G)
where
    F: FnMut() -> Box<dyn mc_render::entity_render::RenderableModel>,
    G: FnMut() -> Box<dyn mc_render::entity_render::RenderableModel>,
{
    ensure_mth();
    let e = base_view();
    let a = 0.5f32;
    let mut m1 = make_trace();
    let expect = replay_trace(&e, m1.as_mut(), humanoid, a);
    let mut m2 = make_bake();
    let mut st = TransformStack::new();
    let mut got = Vec::new();
    bake_mob(
        &e,
        m2.as_mut(),
        humanoid,
        9.5,
        64.0,
        -2.5,
        a,
        &mut st,
        &mut got,
    );
    assert!(!expect.is_empty(), "{name}: 轨迹为空");
    assert_eq!(expect.len(), got.len(), "{name}: 顶点数不符");
    let expect_s = expect.iter().map(vbits).collect::<Vec<_>>().join("|");
    let got_s = got.iter().map(vbits).collect::<Vec<_>>().join("|");
    assert_eq!(expect_s, got_s, "{name}: 顶点位串不一致");
}

#[test]
fn bake_mob_matches_trace_replay() {
    assert_case(
        "zombie",
        true,
        || Box::new(ZombieModel::new()),
        || Box::new(ZombieModel::new()),
    );
    assert_case(
        "pig",
        false,
        || Box::new(PigModel::new(0.0)),
        || Box::new(PigModel::new(0.0)),
    );
    assert_case(
        "quadruped",
        false,
        || Box::new(QuadrupedModel::new(12, 0.0)),
        || Box::new(QuadrupedModel::new(12, 0.0)),
    );
    assert_case(
        "chicken",
        false,
        || Box::new(ChickenModel::new()),
        || Box::new(ChickenModel::new()),
    );
    assert_case(
        "creeper",
        false,
        || Box::new(CreeperModel::new(0.0)),
        || Box::new(CreeperModel::new(0.0)),
    );
}

#[test]
fn hurt_overlay_is_not_baked() {
    ensure_mth();
    let mut e = base_view();
    let mut st = TransformStack::new();
    let mut calm = Vec::new();
    bake_mob(
        &e,
        &mut ZombieModel::new(),
        true,
        9.5,
        64.0,
        -2.5,
        0.5,
        &mut st,
        &mut calm,
    );

    e.hurt_time = 5;
    let mut st2 = TransformStack::new();
    let mut hurt = Vec::new();
    bake_mob(
        &e,
        &mut ZombieModel::new(),
        true,
        9.5,
        64.0,
        -2.5,
        0.5,
        &mut st2,
        &mut hurt,
    );

    assert_eq!(calm.len(), hurt.len(), "受伤 overlay 不应新增顶点");
    assert_eq!(calm.len(), 216, "humanoid 应为 6 部件 × 36 顶点");
}

#[test]
fn brightness_tints_vertex_color() {
    ensure_mth();
    let mut e = base_view();
    e.brightness = 0.5;
    let mut st = TransformStack::new();
    let mut out = Vec::new();
    bake_mob(
        &e,
        &mut ZombieModel::new(),
        true,
        9.5,
        64.0,
        -2.5,
        0.5,
        &mut st,
        &mut out,
    );
    assert!(!out.is_empty());
    assert!(
        out.iter().all(|v| v.color == 0xff7f_7f7f),
        "亮度 0.5 应得到 0xff7f7f7f（ABGR，截断）：{:08x}",
        out[0].color
    );
}
#[test]
fn modulate_color_maps_channels() {
    // 顶点色与 tint 的各通道互不相同，才能暴露通道/位移写错。
    // c = 0x80402010 → a=0x80 b=0x40 g=0x20 r=0x10
    let c0 = 0x8040_2010u32;
    assert_eq!(
        modulate_color([1.0, 1.0, 1.0, 1.0], c0),
        c0,
        "tint=1 应原样返回"
    );
    // tint = (0.5, 0.25, 0.75, 0.5) → r'=8 g'=8 b'=48 a'=64
    let c = modulate_color([0.5, 0.25, 0.75, 0.5], c0);
    let expect = (64u32 << 24) | (48u32 << 16) | (8u32 << 8) | 8u32;
    assert_eq!(c, expect, "ABGR 通道映射错: {c:08x} != {expect:08x}");
}
