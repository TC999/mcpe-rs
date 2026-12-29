//! 受伤/死亡 overlay 烘焙测试（PORT-RENDER-025）。

use mc_render::entity_model::ZombieModel;
use mc_render::entity_render::{bake_mob, bake_mob_overlay, EntityView};
use mc_render::model_bake::modulate_color;
use mc_render::tesselator::Vertex;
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
        brightness: 0.75,
        renderer_id: 11,
    }
}

fn bake(view: &EntityView, overlay: bool) -> Vec<Vertex> {
    let mut model = ZombieModel::new();
    let mut st = TransformStack::new();
    let mut out = Vec::new();
    if overlay {
        bake_mob_overlay(
            view, &mut model, true, 0.0, 64.0, 0.0, 0.0, &mut st, &mut out,
        );
    } else {
        bake_mob(
            view, &mut model, true, 0.0, 64.0, 0.0, 0.0, &mut st, &mut out,
        );
    }
    out
}

#[test]
fn overlay_doubles_vertices_when_hurt() {
    let mut v = base_view();
    v.hurt_time = 5;
    let normal = bake(&v, false);
    let with_overlay = bake(&v, true);
    assert_eq!(
        with_overlay.len(),
        normal.len() * 2,
        "受伤时应有正常+overlay 两遍"
    );
}

#[test]
fn overlay_doubles_vertices_when_dead() {
    let mut v = base_view();
    v.death_time = 5;
    let with_overlay = bake(&v, true);
    assert_eq!(with_overlay.len(), 216 * 2, "死亡时应有正常+overlay 两遍");
}

#[test]
fn overlay_absent_when_not_hurt_or_dead() {
    let v = base_view();
    let normal = bake(&v, false);
    let with_overlay = bake(&v, true);
    assert_eq!(
        with_overlay.len(),
        normal.len(),
        "无受伤/死亡不应多出 overlay 遍"
    );
}

#[test]
fn overlay_second_pass_is_red_semitransparent() {
    let mut v = base_view();
    v.hurt_time = 5;
    let all = bake(&v, true);
    let n = all.len() / 2;
    // 第二遍全部顶点颜色应为 modulate_color([br,0,0,0.4], 原色)。
    let br = v.brightness;
    let expected = modulate_color([br, 0.0, 0.0, 0.4], 0xffff_ffff);
    assert!(
        all[n..].iter().all(|v| v.color == expected),
        "overlay 顶点应为红色半透明: {:08x} vs {:08x}",
        all[n].color,
        expected
    );
}
