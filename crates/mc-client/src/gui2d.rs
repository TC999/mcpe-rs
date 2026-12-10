//! GUI 2D 绘制基元（源 `client/gui/GuiComponent.cpp`）。
//!
//! 对应 PORT-CLIENT-001：`fill` / `fillGradient` / `fillHorizontalGradient` 与两个
//! `blit` 重载的**几何生成**。GL 状态（混合/纹理开关/shade model）不在本模块。

use crate::font::Font;
use mc_render::tesselator::{Tesselator, Vertex};

/// 源 `GuiComponent`（`GuiComponent.h:10-32`）。
#[derive(Debug, Clone, Copy, Default)]
pub struct GuiComponent {
    /// 源 `blitOffset`：`blit` 的 z 值。
    pub blit_offset: f32,
}

impl GuiComponent {
    pub fn new() -> Self {
        Self { blit_offset: 0.0 }
    }

    /// 源 `fill(int x0,y0,x1,y1,col)`：转调浮点版本。
    pub fn fill_int(
        &self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        col: i32,
        t: &mut Tesselator,
    ) -> Vec<Vertex> {
        self.fill(x0 as f32, y0 as f32, x1 as f32, y1 as f32, col, t)
    }

    /// 源 `fill(float...)`（`GuiComponent.cpp:66-87`）：ARGB→ABGR 交换 R/B 后画一个四边形。
    pub fn fill(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        col: i32,
        t: &mut Tesselator,
    ) -> Vec<Vertex> {
        t.begin_quads();
        let c = col as u32;
        let color = (c & 0xff00_ff00) | ((c & 0x00ff_0000) >> 16) | ((c & 0x0000_00ff) << 16);
        t.color_abgr(color);
        t.vertex(x0, y1, 0.0);
        t.vertex(x1, y1, 0.0);
        t.vertex(x1, y0, 0.0);
        t.vertex(x0, y0, 0.0);
        t.end()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_gradient_int(
        &self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        col1: i32,
        col2: i32,
        t: &mut Tesselator,
    ) -> Vec<Vertex> {
        self.fill_gradient(x0 as f32, y0 as f32, x1 as f32, y1 as f32, col1, col2, t)
    }

    /// 源 `fillGradient(float...)`（`GuiComponent.cpp:93-118`）：上 v 色为 col1、下为 col2。
    #[allow(clippy::too_many_arguments)]
    pub fn fill_gradient(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        col1: i32,
        col2: i32,
        t: &mut Tesselator,
    ) -> Vec<Vertex> {
        let a1 = ((col1 >> 24) & 0xff) as f32 / 255.0;
        let r1 = ((col1 >> 16) & 0xff) as f32 / 255.0;
        let g1 = ((col1 >> 8) & 0xff) as f32 / 255.0;
        let b1 = (col1 & 0xff) as f32 / 255.0;
        let a2 = ((col2 >> 24) & 0xff) as f32 / 255.0;
        let r2 = ((col2 >> 16) & 0xff) as f32 / 255.0;
        let g2 = ((col2 >> 8) & 0xff) as f32 / 255.0;
        let b2 = (col2 & 0xff) as f32 / 255.0;

        t.begin_quads();
        t.color_f32(r1, g1, b1, a1);
        t.vertex(x1, y0, 0.0);
        t.vertex(x0, y0, 0.0);
        t.color_f32(r2, g2, b2, a2);
        t.vertex(x0, y1, 0.0);
        t.vertex(x1, y1, 0.0);
        t.end()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_horizontal_gradient_int(
        &self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        col1: i32,
        col2: i32,
        t: &mut Tesselator,
    ) -> Vec<Vertex> {
        self.fill_horizontal_gradient(x0 as f32, y0 as f32, x1 as f32, y1 as f32, col1, col2, t)
    }

    /// 源 `fillHorizontalGradient(float...)`（`GuiComponent.cpp:123-150`）：左 col1、右 col2。
    #[allow(clippy::too_many_arguments)]
    pub fn fill_horizontal_gradient(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        col1: i32,
        col2: i32,
        t: &mut Tesselator,
    ) -> Vec<Vertex> {
        let a1 = ((col1 >> 24) & 0xff) as f32 / 255.0;
        let r1 = ((col1 >> 16) & 0xff) as f32 / 255.0;
        let g1 = ((col1 >> 8) & 0xff) as f32 / 255.0;
        let b1 = (col1 & 0xff) as f32 / 255.0;
        let a2 = ((col2 >> 24) & 0xff) as f32 / 255.0;
        let r2 = ((col2 >> 16) & 0xff) as f32 / 255.0;
        let g2 = ((col2 >> 8) & 0xff) as f32 / 255.0;
        let b2 = (col2 & 0xff) as f32 / 255.0;

        t.begin_quads();
        t.color_f32(r2, g2, b2, a2);
        t.vertex(x1, y0, 0.0);
        t.color_f32(r1, g1, b1, a1);
        t.vertex(x0, y0, 0.0);
        t.color_f32(r1, g1, b1, a1);
        t.vertex(x0, y1, 0.0);
        t.color_f32(r2, g2, b2, a2);
        t.vertex(x1, y1, 0.0);
        t.end()
    }

    /// 源 `blit(int...)`（`GuiComponent.cpp:31-46`）。
    #[allow(clippy::too_many_arguments)]
    pub fn blit_int(
        &self,
        x: i32,
        y: i32,
        sx: i32,
        sy: i32,
        w: i32,
        h: i32,
        sw: i32,
        sh: i32,
        t: &mut Tesselator,
    ) -> Vec<Vertex> {
        let sw = if sw == 0 { w } else { sw };
        let sh = if sh == 0 { h } else { sh };
        let us = 1.0f32 / 256.0f32;
        let vs = 1.0f32 / 256.0f32;
        t.begin_quads();
        t.vertex_uv(
            x as f32,
            (y + h) as f32,
            self.blit_offset,
            sx as f32 * us,
            (sy + sh) as f32 * vs,
        );
        t.vertex_uv(
            (x + w) as f32,
            (y + h) as f32,
            self.blit_offset,
            (sx + sw) as f32 * us,
            (sy + sh) as f32 * vs,
        );
        t.vertex_uv(
            (x + w) as f32,
            y as f32,
            self.blit_offset,
            (sx + sw) as f32 * us,
            sy as f32 * vs,
        );
        t.vertex_uv(
            x as f32,
            y as f32,
            self.blit_offset,
            sx as f32 * us,
            sy as f32 * vs,
        );
        t.end()
    }

    /// 源 `blit(float...)`（`GuiComponent.cpp:47-61`）。
    #[allow(clippy::too_many_arguments)]
    pub fn blit(
        &self,
        x: f32,
        y: f32,
        sx: i32,
        sy: i32,
        w: f32,
        h: f32,
        sw: i32,
        sh: i32,
        t: &mut Tesselator,
    ) -> Vec<Vertex> {
        let sw = if sw == 0 { w as i32 } else { sw };
        let sh = if sh == 0 { h as i32 } else { sh };
        let us = 1.0f32 / 256.0f32;
        let vs = 1.0f32 / 256.0f32;
        t.begin_quads();
        t.vertex_uv(
            x,
            y + h,
            self.blit_offset,
            sx as f32 * us,
            (sy + sh) as f32 * vs,
        );
        t.vertex_uv(
            x + w,
            y + h,
            self.blit_offset,
            (sx + sw) as f32 * us,
            (sy + sh) as f32 * vs,
        );
        t.vertex_uv(
            x + w,
            y,
            self.blit_offset,
            (sx + sw) as f32 * us,
            sy as f32 * vs,
        );
        t.vertex_uv(x, y, self.blit_offset, sx as f32 * us, sy as f32 * vs);
        t.end()
    }
}
impl GuiComponent {
    /// 源 `GuiComponent::drawString`（`GuiComponent.cpp:18-21`）：阴影绘制。
    #[allow(clippy::too_many_arguments)]
    pub fn draw_string(
        &self,
        font: &Font,
        t: &mut Tesselator,
        s: &str,
        x: i32,
        y: i32,
        color: i32,
    ) -> Vec<Vertex> {
        font.draw_shadow_slow(t, s, x as f32, y as f32, color)
    }

    /// 源 `GuiComponent::drawCenteredString`（`GuiComponent.cpp:10-13`）：先减去半宽/半高。
    #[allow(clippy::too_many_arguments)]
    pub fn draw_centered_string(
        &self,
        font: &Font,
        t: &mut Tesselator,
        s: &str,
        x: i32,
        y: i32,
        color: i32,
    ) -> Vec<Vertex> {
        let cx = x - font.width(s) / 2;
        let cy = y - font.height(s) / 2;
        font.draw_shadow_slow(t, s, cx as f32, cy as f32, color)
    }
}
