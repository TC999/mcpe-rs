//! Spider 死亡翻转角度测试（PORT-RENDER-028）。

use mc_render::entity_model::SpiderModel;
use mc_render::entity_render::{flip_degrees, Dispatcher, EntityView, RENDERER_SPIDER};
use mc_render::transform::{Op, TransformStack};

fn base_view(renderer_id: i32) -> EntityView {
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
        height_offset: 0.9,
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
        renderer_id,
    }
}

#[test]
fn flip_degrees_match_source() {
    assert_eq!(flip_degrees(&base_view(RENDERER_SPIDER)), 180.0);
    assert_eq!(flip_degrees(&base_view(11)), 90.0);
}

#[test]
fn death_rotation_uses_flip_degrees() {
    let fall = (0.72f32).sqrt().min(1.0);
    for (rid, deg) in [(RENDERER_SPIDER, 180.0f32), (11, 90.0f32)] {
        let mut v = base_view(rid);
        v.death_time = 10;
        let mut m = SpiderModel::new();
        let mut st = TransformStack::new();
        Dispatcher::default().render(&v, 0.0, false, &mut m, &mut st);
        let want = fall * deg;
        let found = st.trace().iter().any(|op| match op {
            Op::Rotate(r) => {
                r[1] == 0.0 && r[2] == 0.0 && r[3] == 1.0 && (r[0] - want).abs() < 1e-4
            }
            _ => false,
        });
        assert!(found, "renderer {rid}: 未找到死亡翻转 {want}");
    }
}
