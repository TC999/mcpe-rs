//! 世界列表条目绘制（源 `WorldSelectionList::renderItem`，`SelectWorldScreen.cpp:54-87`）。
//!
//! 对应 PORT-CLIENT-027：按「离屏幕中心越远越暗」的系数计算两种文字颜色、
//! 四行文字位置，以及 64×48 预览图的顶点与颜色。

use crate::font::Font;
use crate::gui2d::GuiComponent;
use mc_render::tesselator::{Tesselator, Vertex};

/// 源 `Max(a, b)` 辅助。
pub fn max_f(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

/// 条目绘制的几何与颜色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemLayout {
    pub center_x: i32,
    pub text_x: i32,
    pub text_y: i32,
    pub text_color: i32,
    pub text_color2: i32,
    pub image_y: i32,
}

/// 源 `renderItem` 的几何计算（`a0` 亮度 → 两种颜色）。
pub fn item_layout(width: i32, item_width: i32, x: i32, y: i32) -> ItemLayout {
    let center_x = x + item_width / 2;

    let mut a0 = max_f(1.1 - (width / 2 - center_x).abs() as f32 * 0.0055, 0.2);
    if a0 > 1.0 {
        a0 = 1.0;
    }
    let text_color = (255.0 * a0) as i32 * 0x010101;
    let text_color2 = (140.0 * a0) as i32 * 0x010101;

    let text_y = y + 42;
    let text_x = center_x - item_width / 2 + 5;

    ItemLayout {
        center_x,
        text_x,
        text_y,
        text_color,
        text_color2,
        image_y: y - 8,
    }
}

/// 四行文字（源顺序：颜色1、颜色2、颜色2、颜色2，行距 10）。
pub fn item_texts(
    font: &Font,
    t: &mut Tesselator,
    layout: &ItemLayout,
    lines: &[String; 4],
) -> Vec<Vertex> {
    let g = GuiComponent::new();
    let mut out = g.draw_string(
        font,
        t,
        &lines[0],
        layout.text_x,
        layout.text_y,
        layout.text_color,
    );
    for (i, line) in lines.iter().enumerate().skip(1) {
        out.extend(g.draw_string(
            font,
            t,
            line,
            layout.text_x,
            layout.text_y + 10 * i as i32,
            layout.text_color2,
        ));
    }
    out
}

/// 预览图四边形（源 `(centerx±32, IY..IY+48)`，颜色 = textColor）。
pub fn item_image_quad(t: &mut Tesselator, layout: &ItemLayout, blit_offset: f32) -> Vec<Vertex> {
    let cx = layout.center_x as f32;
    let iy = layout.image_y as f32;
    t.begin_quads();
    t.color_rgb_packed(layout.text_color);
    t.vertex_uv(cx - 32.0, iy, blit_offset, 0.0, 0.0);
    t.vertex_uv(cx - 32.0, iy + 48.0, blit_offset, 0.0, 1.0);
    t.vertex_uv(cx + 32.0, iy + 48.0, blit_offset, 1.0, 1.0);
    t.vertex_uv(cx + 32.0, iy, blit_offset, 1.0, 0.0);
    t.end()
}
