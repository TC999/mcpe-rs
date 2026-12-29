//! 掉落物 / 点燃 TNT / 下落方块的几何烘焙（源 `ItemRenderer` / `TntRenderer` / `FallingTileRenderer`）。
//!
//! 对应 PORT-RENDER-024。三者都把「GL 变换栈 + Tesselator」合成世界空间顶点，
//! 由调用方（窗口实体批次）上传绘制。

use crate::model_bake::transform_vertex;
use crate::tesselator::{Tesselator, Vertex};
use crate::tile_renderer::{render_block, render_tile_block, FaceParams, RenderLevel};
use crate::transform::TransformStack;
use mc_core::mth;
use mc_core::random::Random;

/// 掉落物渲染输入（源 `ItemRenderer::render` 的参数快照）。
#[derive(Debug, Clone)]
pub struct ItemRenderInput {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// 帧插值系数 `a`。
    pub a: f32,
    pub age: i32,
    pub bob_offs: f32,
    /// 堆叠数量（决定 count 1..4）。
    pub count: i32,
    /// 物品 id（<256 且可渲染方块时走 3D 路径）。
    pub item_id: i32,
    /// 源 `ItemInstance::getIcon()` 的图集格索引。
    pub icon: i32,
    /// 实体亮度（源 `getBrightness(a)`）。
    pub brightness: f32,
    /// 源 `EntityRenderDispatcher::playerRotY`。
    pub player_rot_y: f32,
    /// `id < 256 && TileRenderer::canRender(shape)`。
    pub is_block_3d: bool,
    /// 3D 路径的方块形状与六面纹理。
    pub block_shape: FaceParams,
    pub block_tex: [i32; 6],
    /// 源 `shape == SHAPE_CROSS_TEXTURE || shape == SHAPE_TORCH`。
    pub cross_or_torch: bool,
    /// 源 `id == sand || id == sandStone`（亮度 ×0.8）。
    pub sand_or_sandstone: bool,
}

/// 掉落物顶点烘焙（源 `ItemRenderer::render`，`ItemRenderer.cpp:33-123`）。
pub fn render_item_entity(inp: &ItemRenderInput) -> Vec<Vertex> {
    let mut rnd = Random::new(187);
    let bob = mth::sin((inp.age as f32 + inp.a) / 10.0 + inp.bob_offs) * 0.1 + 0.1;
    let spin = ((inp.age as f32 + inp.a) / 20.0 + inp.bob_offs) * mth::RADDEG;
    let count = if inp.count > 20 {
        4
    } else if inp.count > 5 {
        3
    } else if inp.count > 1 {
        2
    } else {
        1
    };

    let mut st = TransformStack::new();
    st.translate(inp.x, inp.y + bob, inp.z);
    let mut out = Vec::new();
    if inp.is_block_3d {
        st.rotate(spin, 0.0, 1.0, 0.0);
        let mut br = inp.brightness;
        if inp.sand_or_sandstone {
            br *= 0.8;
        }
        let s = if inp.cross_or_torch { 0.5 } else { 0.25 };
        st.scale(s, s, s);
        for i in 0..count {
            if i > 0 {
                st.push();
                let xo = (rnd.next_float() * 2.0 - 1.0) * 0.2 / s;
                let yo = (rnd.next_float() * 2.0 - 1.0) * 0.2 / s;
                let zo = (rnd.next_float() * 2.0 - 1.0) * 0.2 / s;
                st.translate(xo, yo, zo);
            }
            let mut t = Tesselator::new();
            for v in render_tile_block(&mut t, &inp.block_shape, inp.block_tex, [br, br, br, 1.0]) {
                out.push(transform_vertex(st.current(), &v));
            }
            if i > 0 {
                st.pop();
            }
        }
    } else {
        st.scale(0.5, 0.5, 0.5);
        let icon = inp.icon;
        let u0 = ((icon % 16) * 16) as f32 / 256.0;
        let u1 = ((icon % 16) * 16 + 16) as f32 / 256.0;
        let v0 = ((icon / 16) * 16) as f32 / 256.0;
        let v1 = ((icon / 16) * 16 + 16) as f32 / 256.0;
        let r = 1.0f32;
        let xo0 = 0.5f32;
        let yo0 = 0.25f32;
        for i in 0..count {
            st.push();
            if i > 0 {
                let xo = (rnd.next_float() * 2.0 - 1.0) * 0.3;
                let yo = (rnd.next_float() * 2.0 - 1.0) * 0.3;
                let zo = (rnd.next_float() * 2.0 - 1.0) * 0.3;
                st.translate(xo, yo, zo);
            }
            st.rotate(180.0 - inp.player_rot_y, 0.0, 1.0, 0.0);
            let mut t = Tesselator::new();
            t.begin_quads();
            t.color_f32(inp.brightness, inp.brightness, inp.brightness, 1.0);
            t.vertex_uv(0.0 - xo0, 0.0 - yo0, 0.0, u0, v1);
            t.vertex_uv(r - xo0, 0.0 - yo0, 0.0, u1, v1);
            t.vertex_uv(r - xo0, 1.0 - yo0, 0.0, u1, v0);
            t.vertex_uv(0.0 - xo0, 1.0 - yo0, 0.0, u0, v0);
            for v in t.end() {
                out.push(transform_vertex(st.current(), &v));
            }
            st.pop();
        }
    }
    out
}

/// 点燃 TNT 主通道（源 `TntRenderer::render`，`TntRenderer.cpp:12-46`）。
///
/// 白闪叠加（关纹理 + `SRC_ALPHA/DST_ALPHA` 混合）不烘焙。
#[allow(clippy::too_many_arguments)]
pub fn render_tnt(
    life: i32,
    a: f32,
    x: f32,
    y: f32,
    z: f32,
    brightness: f32,
    shape: &FaceParams,
    tex: [i32; 6],
) -> Vec<Vertex> {
    let mut st = TransformStack::new();
    st.translate(x, y, z);
    if life as f32 - a + 1.0 < 10.0 {
        let mut g = (1.0 - ((life as f32 - a + 1.0) / 10.0)).clamp(0.0, 1.0);
        g = g * g;
        g = g * g;
        let s = 1.0 + g * 0.3;
        st.scale(s, s, s);
    }
    let mut t = Tesselator::new();
    let mut out = Vec::new();
    for v in render_tile_block(
        &mut t,
        shape,
        tex,
        [brightness, brightness, brightness, 1.0],
    ) {
        out.push(transform_vertex(st.current(), &v));
    }
    out
}

/// 下落方块（源 `FallingTileRenderer::render`，`FallingTileRenderer.cpp:16-31`）。
///
/// 亮度按 `floor(ex/ey/ez)` 处的世界查询，几何中心随实体 `(ex,ey,ez)` 平移。
pub fn render_falling_tile<L: RenderLevel + ?Sized>(
    level: &L,
    shape: &FaceParams,
    tex: [i32; 6],
    ex: f32,
    ey: f32,
    ez: f32,
) -> Vec<Vertex> {
    let mut t = Tesselator::new();
    let mut verts = render_block(
        &mut t,
        level,
        shape,
        tex,
        mth::floor(ex),
        mth::floor(ey),
        mth::floor(ez),
    );
    for v in &mut verts {
        v.x += ex;
        v.y += ey;
        v.z += ez;
    }
    verts
}
