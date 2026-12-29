//! ItemRenderer / TntRenderer / FallingTileRenderer 烘焙单元测试（PORT-RENDER-024）。

use mc_render::entity_special_render::{
    render_falling_tile, render_item_entity, render_tnt, ItemRenderInput,
};
use mc_render::tile_renderer::{BlockFace, FaceParams, RenderLevel};

/// 固定亮度的测试世界。
struct FlatLevel;
impl RenderLevel for FlatLevel {
    fn get_brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
        1.0
    }
    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> bool {
        true
    }
}

fn base_input() -> ItemRenderInput {
    mc_core::mth::init_mth();
    ItemRenderInput {
        x: 0.0,
        y: 64.0,
        z: 0.0,
        a: 0.0,
        age: 0,
        bob_offs: 0.0,
        count: 1,
        item_id: 256,
        icon: 0,
        brightness: 1.0,
        player_rot_y: 0.0,
        is_block_3d: false,
        block_shape: FaceParams::FULL,
        block_tex: [8, 8, 8, 8, 8, 8],
        cross_or_torch: false,
        sand_or_sandstone: false,
    }
}

#[test]
fn flat_item_vertex_count_by_stack() {
    // 源 count 阈值：>20 → 4 份，>5 → 3 份，>1 → 2 份，否则 1 份
    for (count, expect) in [(1, 6usize), (2, 12), (6, 18), (21, 24)] {
        let mut inp = base_input();
        inp.count = count;
        assert_eq!(
            render_item_entity(&inp).len(),
            expect,
            "count={count} 应得 {expect} 顶点"
        );
    }
}

#[test]
fn flat_item_icon_uv_matches_atlas_cell() {
    let mut inp = base_input();
    inp.icon = 0x21; // 2 行 1 列
    let verts = render_item_entity(&inp);
    let icon: i32 = inp.icon;
    let col = icon % 16;
    let row = icon / 16;
    let u0 = (col * 16) as f32 / 256.0;
    let u1 = (col * 16 + 16) as f32 / 256.0;
    let v0 = (row * 16) as f32 / 256.0;
    let v1 = (row * 16 + 16) as f32 / 256.0;
    assert_eq!(verts[0].u, u0);
    assert_eq!(verts[0].v, v1);
    assert_eq!(verts[1].u, u1);
    assert_eq!(verts[2].v, v0);
}

#[test]
fn block_item_uses_36_vertices_for_one_copy() {
    let mut inp = base_input();
    inp.item_id = 1;
    inp.is_block_3d = true;
    assert_eq!(render_item_entity(&inp).len(), 36);
}

#[test]
fn tnt_scales_only_when_fuse_below_10() {
    let shape = FaceParams::FULL;
    let tex = [8, 8, 8, 8, 8, 8];
    let far = render_tnt(20, 0.0, 0.0, 64.0, 0.0, 1.0, &shape, tex);
    assert_eq!(far.len(), 36);
    // 未缩放：y 范围应为 [63.5, 64.5]
    let lo = far.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
    let hi = far.iter().map(|v| v.y).fold(f32::NEG_INFINITY, f32::max);
    assert!((lo - 63.5).abs() < 1e-4, "lo={lo}");
    assert!((hi - 64.5).abs() < 1e-4, "hi={hi}");

    // life=5, a=0 → life-a+1 = 6 < 10 → g = 0.4, g^2=0.16, g^4=0.0256, s=1.00768
    let near = render_tnt(5, 0.0, 0.0, 64.0, 0.0, 1.0, &shape, tex);
    let lo = near.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
    let hi = near.iter().map(|v| v.y).fold(f32::NEG_INFINITY, f32::max);
    let half = 0.5 * 1.00768;
    assert!((lo - (64.0 - half)).abs() < 1e-4, "lo={lo}");
    assert!((hi - (64.0 + half)).abs() < 1e-4, "hi={hi}");
}

#[test]
fn falling_tile_translates_vertices() {
    let level = FlatLevel;
    let shape = FaceParams::FULL;
    let tex = [8, 8, 8, 8, 8, 8];
    let verts = render_falling_tile(&level, &shape, tex, 2.25, 70.5, -3.75);
    assert_eq!(verts.len(), 36);
    let lo = verts.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
    let hi = verts.iter().map(|v| v.y).fold(f32::NEG_INFINITY, f32::max);
    assert!((lo - (70.5 - 0.5)).abs() < 1e-4, "lo={lo}");
    assert!((hi - (70.5 + 0.5)).abs() < 1e-4, "hi={hi}");
}

#[test]
fn flat_item_applies_bob_and_rotation() {
    mc_core::mth::init_mth();
    let inp = base_input();
    // age=0,a=0,bobOffs=0 → bob = sin(0)*0.1+0.1 = 0.1
    let verts = render_item_entity(&inp);
    let cy = verts.iter().map(|v| v.y).sum::<f32>() / verts.len() as f32;
    // quad 的 y 为 0-yo..1-yo = -0.25..0.75，缩放 0.5 后中心在 +0.125，平移 bob 0.1 → 64.225
    assert!((cy - 64.225).abs() < 1e-4, "cy={cy}");
}
