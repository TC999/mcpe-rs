//! 物品图标（源 `client/renderer/entity/ItemRenderer.cpp` 的 GUI 路径）。
//!
//! 对应 PORT-CLIENT-011：`getAtlasPos` 的映射表与按 aux 的变体、`renderGuiItem` 的
//! 图集四边形、`fillRect` 与伤害条装饰。`renderGuiItemCorrect`（3D 方块图标）依赖
//! TileRenderer/ItemInHandRenderer，另行成卡。

use mc_render::tesselator::{Tesselator, Vertex};

pub static AUX_6: [i16; 16] = [
    139, 140, 141, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
];
pub static AUX_17: [i16; 16] = [
    16, 17, 18, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
];
pub static AUX_18: [i16; 16] = [
    79, 80, 81, -1, 79, 80, 81, -1, 79, 80, 81, -1, 79, 80, 81, -1,
];
pub static AUX_24: [i16; 16] = [
    11, 12, 13, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
];
pub static AUX_35: [i16; 16] = [
    52, 59, 58, 57, 56, 55, 54, 53, 67, 66, 65, 64, 63, 62, 61, 60,
];
pub static AUX_44: [i16; 16] = [
    28, 32, 30, 29, 31, 33, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
];
pub static AUX_98: [i16; 16] = [1, 2, 3, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1];
pub static AUX_155: [i16; 16] = [
    34, 36, 35, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
];
pub static AUX_263: [i16; 16] = [
    230, 151, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
];
pub static AUX_351: [i16; 16] = [
    -1, 152, 154, -1, 193, 215, 216, -1, -1, 217, 218, 219, 220, 221, 222, 144,
];
pub static MAPPER: [i16; 407] = [
    -1, 7, 9, 8, 0, 5, -2, -1, -1, -1, -1, -1, 14, 15, 39, 38, 37, -2, -2, -1, 49, 41, 46, -1, -2,
    -1, -1, -1, -1, -1, 235, -1, -1, -1, -1, -2, -1, 134, 135, 136, 137, 43, 44, -1, -2, 6, 76, 71,
    4, 47, 129, -1, -1, 22, 74, -1, 40, 45, 72, -1, -1, 75, -1, -1, -1, 128, -1, 21, -1, -1, -1,
    -1, -1, 42, -1, -1, -1, -1, -1, -1, 48, 77, 10, 236, -1, 69, -1, 20, -1, 50, -1, -1, -1, -1,
    -1, -1, 68, -1, -2, -1, -1, -1, 130, 78, -1, -1, -1, 70, 23, 25, -1, -1, 19, -1, 26, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 24, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -2, 27, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, 73, -1, 51, -1, -1, -1, -1, -1, 82, -1, -1, 174, 173, 175, 231,
    234, 147, 190, -2, 153, 150, 149, 146, 185, 166, 164, 167, 186, 170, 169, 171, 187, 177, 176,
    178, 165, 195, 194, 188, 181, 180, 182, 189, 191, 228, 168, 172, 145, 179, 183, 142, 233, 232,
    198, 200, 201, 202, -1, -1, -1, -1, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212, 213, 214,
    192, 156, 157, 133, -1, 148, 131, -1, -1, -1, -1, -1, -1, -1, 226, -1, 199, -1, 159, 158, 138,
    224, 225, -1, -1, -1, -1, -1, -1, -1, 227, -1, -1, -2, 223, 229, -1, 132, -1, -1, -1, 184, 196,
    -1, 143, 160, 161, 162, 163, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 155,
    197,
];

/// 源 `ItemRenderer::getAtlasPos`（`ItemRenderer.cpp:142-167`）。
pub fn get_atlas_pos(id: i32, aux: i32) -> i32 {
    if id < 0 || id as usize >= MAPPER.len() {
        return -1;
    }
    let tex_id = MAPPER[id as usize];
    if tex_id != -2 {
        return tex_id as i32;
    }
    let a = (aux & 15) as usize;
    let table: Option<&[i16; 16]> = match id {
        6 => Some(&AUX_6),
        17 => Some(&AUX_17),
        18 => Some(&AUX_18),
        24 => Some(&AUX_24),
        35 => Some(&AUX_35),
        44 => Some(&AUX_44),
        98 => Some(&AUX_98),
        155 => Some(&AUX_155),
        263 => Some(&AUX_263),
        351 => Some(&AUX_351),
        _ => None,
    };
    match table {
        Some(t) => t[a] as i32,
        None => -1,
    }
}

/// 源 `renderGuiItem` 的图集 UV（`i < 128` 用 48/512 步长，否则 16/512 且下移 27 行）。
pub fn icon_uv(i: i32) -> [f32; 4] {
    if i < 128 {
        let p = 48.0f32 / 512.0f32;
        let u0 = (i % 10) as f32 * p;
        let v0 = (i / 10) as f32 * p;
        [u0, v0, u0 + p, v0 + p]
    } else {
        let i = i - 128;
        let p = 16.0f32 / 512.0f32;
        let u0 = (i & 31) as f32 * p;
        let v0 = 27.0f32 * p + (i >> 5) as f32 * p;
        [u0, v0, u0 + p, v0 + p]
    }
}

/// 图集四边形（源 `renderGuiItem` 的 `i >= 0` 分支）。
#[allow(clippy::too_many_arguments)]
pub fn render_gui_item_quad(
    t: &mut Tesselator,
    id: i32,
    aux: i32,
    count: i32,
    item_exists: bool,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> Option<Vec<Vertex>> {
    if !item_exists {
        return None;
    }
    let i = get_atlas_pos(id, aux);
    if i < 0 {
        return None;
    }
    let [u0, v0, u1, v1] = icon_uv(i);
    t.begin_quads();
    t.color_abgr(if count > 0 { 0xffff_ffff } else { 0x60ff_ffff });
    t.vertex_uv(x, y + h, 0.0, u0, v1);
    t.vertex_uv(x + w, y + h, 0.0, u1, v1);
    t.vertex_uv(x + w, y, 0.0, u1, v0);
    t.vertex_uv(x, y, 0.0, u0, v0);
    Some(t.end())
}

/// 源 `ItemRenderer::fillRect`（`ItemRenderer.cpp:253-262`）。
pub fn fill_rect(t: &mut Tesselator, x: f32, y: f32, w: f32, h: f32, c: i32) -> Vec<Vertex> {
    t.begin_quads();
    t.color_rgb_packed(c);
    t.vertex(x, y, 0.0);
    t.vertex(x, y + h, 0.0);
    t.vertex(x + w, y + h, 0.0);
    t.vertex(x + w, y, 0.0);
    t.end()
}

/// 源 `ItemRenderer::renderGuiItemDecorations`（`ItemRenderer.cpp:229-251`）：伤害条。
pub fn render_gui_item_decorations(
    t: &mut Tesselator,
    count: i32,
    damage: i32,
    max_damage: i32,
    x: f32,
    y: f32,
) -> Vec<Vertex> {
    let mut out = Vec::new();
    if !(count > 0 && damage > 0) {
        return out;
    }
    let p = (13.5f32 - damage as f32 * 13.0f32 / max_damage as f32).floor();
    let cc = (255.5f32 - damage as f32 * 255.0f32 / max_damage as f32).floor() as i32;
    let ca = ((255 - cc) << 16) | (cc << 8);
    let cb = (((255 - cc) / 4) << 16) | ((255 / 4) << 8);
    out.extend(fill_rect(t, x + 2.0, y + 13.0, 13.0, 1.0, 0x000000));
    out.extend(fill_rect(t, x + 2.0, y + 13.0, 12.0, 1.0, cb));
    out.extend(fill_rect(t, x + 2.0, y + 13.0, p, 1.0, ca));
    out
}
