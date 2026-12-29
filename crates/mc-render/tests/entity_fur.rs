//! 自定义 tint 烘焙与羊皮毛层模型测试（PORT-RENDER-026）。

use mc_render::entity_model::{SheepFurModel, SheepModel};
use mc_render::entity_render::{bake_mob, bake_mob_tinted, EntityView};
use mc_render::model_bake::modulate_color;
use mc_render::transform::TransformStack;

fn base_view() -> EntityView {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(mc_core::mth::init_mth);
    EntityView {
        x: 0.0,
        y: 64.0,
        z: 0.0,
        x_old: 0.0,
        y_old: 64.0,
        z_old: 0.0,
        y_rot: 0.0,
        y_rot_o: 0.0,
        x_rot: 0.0,
        x_rot_o: 0.0,
        y_body_rot: 0.0,
        y_body_rot_o: 0.0,
        height_offset: 1.62,
        walk_anim_speed: 0.0,
        walk_anim_speed_o: 0.0,
        walk_anim_pos: 0.0,
        tick_count: 0,
        death_time: 0,
        hurt_time: 0,
        attack_anim: 0.0,
        o_attack_anim: 0.0,
        is_baby: false,
        is_sneaking: false,
        has_carried_item: false,
        brightness: 0.8,
        renderer_id: 9,
    }
}

#[test]
fn tinted_matches_plain_when_tint_is_brightness() {
    let v = base_view();
    let mut m1 = SheepModel::new();
    let mut m2 = SheepModel::new();
    let mut st1 = TransformStack::new();
    let mut st2 = TransformStack::new();
    let mut a = Vec::new();
    let mut b = Vec::new();
    bake_mob(&v, &mut m1, false, 0.0, 64.0, 0.0, 0.0, &mut st1, &mut a);
    bake_mob_tinted(
        &v,
        &mut m2,
        false,
        0.0,
        64.0,
        0.0,
        0.0,
        &mut st2,
        [0.8, 0.8, 0.8, 1.0],
        &mut b,
    );
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b.iter()) {
        assert_eq!(
            (x.x, x.y, x.z, x.u, x.v, x.color),
            (y.x, y.y, y.z, y.u, y.v, y.color)
        );
    }
}

#[test]
fn custom_tint_modulates_vertex_color() {
    let v = base_view();
    let mut m1 = SheepFurModel::new();
    let mut m2 = SheepFurModel::new();
    let mut st1 = TransformStack::new();
    let mut st2 = TransformStack::new();
    let mut plain = Vec::new();
    let mut tinted = Vec::new();
    let tint = [0.72, 0.4, 0.68, 1.0];
    bake_mob_tinted(
        &v,
        &mut m1,
        false,
        0.0,
        64.0,
        0.0,
        0.0,
        &mut st1,
        [1.0, 1.0, 1.0, 1.0],
        &mut plain,
    );
    bake_mob_tinted(
        &v,
        &mut m2,
        false,
        0.0,
        64.0,
        0.0,
        0.0,
        &mut st2,
        tint,
        &mut tinted,
    );
    assert!(!plain.is_empty(), "SheepFurModel 应有顶点");
    assert_eq!(plain.len(), tinted.len());
    for (p, t) in plain.iter().zip(tinted.iter()) {
        assert_eq!(modulate_color(tint, p.color), t.color);
    }
}

#[test]
fn sheep_fur_model_bakes_nonempty() {
    let v = base_view();
    let mut m = SheepFurModel::new();
    let mut st = TransformStack::new();
    let mut out = Vec::new();
    bake_mob_tinted(
        &v,
        &mut m,
        false,
        0.0,
        64.0,
        0.0,
        0.0,
        &mut st,
        [0.8, 0.8, 0.8, 1.0],
        &mut out,
    );
    assert!(!out.is_empty(), "SheepFurModel 烘焙结果不应为空");
}
