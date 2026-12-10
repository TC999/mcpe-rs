//! 天空与云层几何（源 `LevelRenderer::generateSky` / `renderClouds`）。
//!
//! 对应 PORT-RENDER-019。两者都是**纯顶点生成**：
//!
//! - `generateSky`（`LevelRenderer.cpp:100-127`）：128 格步长的水平网格，y=16
//! - `renderClouds`（`:1021-1069`）：32 格步长的云层网格，含滚动偏移与纹理坐标
//!
//! 纹理绑定/混合/GL 状态不在本模块；只产出 `Tesselator` 顶点。

use crate::tesselator::{Tesselator, Vertex};
use mc_core::mth;

/// 源 `generateSky()`（`LevelRenderer.cpp:100-127`）。
///
/// 返回 (顶点数组, `skyVertexCount`)。`skyVertexCount` = 输入顶点数（每格 4）。
pub fn generate_sky(t: &mut Tesselator) -> (Vec<Vertex>, usize) {
    let s: i32 = 128;
    let d: i32 = (256 / s) + 2;
    let yy: f32 = 16.0;

    t.begin_quads();
    let mut sky_vertex_count = 0usize;
    let mut xx = -s * d;
    while xx <= s * d {
        let mut zz = -s * d;
        while zz <= s * d {
            t.vertex(xx as f32 + 0.0, yy, zz as f32 + 0.0);
            t.vertex((xx + s) as f32, yy, zz as f32 + 0.0);
            t.vertex((xx + s) as f32, yy, (zz + s) as f32);
            t.vertex(xx as f32 + 0.0, yy, (zz + s) as f32);
            sky_vertex_count += 4;
            zz += s;
        }
        xx += s;
    }
    let verts = t.end();
    (verts, sky_vertex_count)
}

/// 云层渲染输入（源 `mc->player` 的插值位置、`ticks`、云颜色）。
#[derive(Debug, Clone, Copy)]
pub struct CloudParams {
    pub player_xo: f32,
    pub player_x: f32,
    pub player_zo: f32,
    pub player_z: f32,
    pub player_y_old: f32,
    pub player_y: f32,
    pub ticks: i32,
    pub alpha: f32,
    pub cloud_color: [f32; 3],
}

/// 源 `renderClouds(alpha)`（`LevelRenderer.cpp:1021-1069`）的顶点生成部分。
pub fn render_clouds(t: &mut Tesselator, p: &CloudParams) -> Vec<Vertex> {
    let y_offs = p.player_y_old + (p.player_y - p.player_y_old) * p.alpha;
    let s: i32 = 32;
    let d: i32 = 256 / s;

    let scale = 1.0f32 / 2048.0f32;
    let time = p.ticks as f32 + p.alpha;
    let mut xo = p.player_xo + (p.player_x - p.player_xo) * p.alpha + time * 0.03f32;
    let mut zo = p.player_zo + (p.player_z - p.player_zo) * p.alpha;
    let x_offs = mth::floor(xo / 2048.0f32);
    let z_offs = mth::floor(zo / 2048.0f32);
    xo -= x_offs as f32 * 2048.0f32;
    zo -= z_offs as f32 * 2048.0f32;

    let yy = 128.0f32 - y_offs + 0.33f32;
    let uo = xo * scale;
    let vo = zo * scale;

    t.begin_quads();
    t.color_f32(p.cloud_color[0], p.cloud_color[1], p.cloud_color[2], 0.8);

    let lim = s * d;
    let mut xx = -lim;
    while xx < lim {
        let mut zz = -lim;
        while zz < lim {
            t.vertex_uv(
                xx as f32,
                yy,
                (zz + s) as f32,
                xx as f32 * scale + uo,
                (zz + s) as f32 * scale + vo,
            );
            t.vertex_uv(
                (xx + s) as f32,
                yy,
                (zz + s) as f32,
                (xx + s) as f32 * scale + uo,
                (zz + s) as f32 * scale + vo,
            );
            t.vertex_uv(
                (xx + s) as f32,
                yy,
                zz as f32,
                (xx + s) as f32 * scale + uo,
                zz as f32 * scale + vo,
            );
            t.vertex_uv(
                xx as f32,
                yy,
                zz as f32,
                xx as f32 * scale + uo,
                zz as f32 * scale + vo,
            );
            zz += s;
        }
        xx += s;
    }
    t.end()
}
