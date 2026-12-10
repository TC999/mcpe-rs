//! 位图字体（源 `client/gui/Font.cpp`）。
//!
//! 对应 PORT-CLIENT-002：`Font::init` 的字符宽度推导（扫描字体纹理 alpha）、
//! `buildChar` 的字符四边形、`drawSlow`/`drawShadow` 的顶点生成，以及 `width`/`height`/`sanitize`。
//!
//! # 范围
//!
//! - 字形网格：16 列 × 16 行，单元 8×8，纹理 128×128
//! - 源 `draw()` 的显示列表/§ 颜色码路径不在本卡（VBO 路径 `drawSlow` 才是几何基准）

use mc_render::tesselator::{Tesselator, Vertex};
use mc_render::texture::TextureAtlas;

/// 源 `Font`（`Font.h:14-61`）的纯数据部分。
#[derive(Debug, Clone)]
pub struct Font {
    pub char_widths: [i32; 256],
    pub fchar_widths: [f32; 256],
    pub line_height: i32,
    pub x: i32,
    pub y: i32,
    pub cols: i32,
    pub rows: i32,
}

impl Default for Font {
    fn default() -> Self {
        Self::new()
    }
}

impl Font {
    /// 源构造器默认值（`Font.cpp:11-25`）：`_cols=16`, `_rows=16`, `lineHeight=10`。
    pub fn new() -> Self {
        Font {
            char_widths: [0; 256],
            fchar_widths: [0.0; 256],
            line_height: 10,
            x: 0,
            y: 0,
            cols: 16,
            rows: 16,
        }
    }

    /// 源 `Font::init`（`Font.cpp:52-108`）的宽度推导：对每个字形从右向左扫描 8 列，
    /// 找到第一个非空列（该列存在 alpha>0 的像素），宽度 = x + 2。
    pub fn init(&mut self, tex: &TextureAtlas) {
        let w = tex.width as i32;
        let num_chars = self.rows * self.cols;
        for i in 0..num_chars {
            let xt = i % self.cols;
            let yt = i / self.cols;
            let mut x = 7i32;
            while x >= 0 {
                let x_pixel = self.x + xt * 8 + x;
                let mut empty_column = true;
                let mut y = 0i32;
                while y < 8 && empty_column {
                    let y_pixel = self.y + (yt * 8 + y) * w;
                    let idx = ((x_pixel + y_pixel) << 2) as usize;
                    let alpha = tex.rgba[idx];
                    if alpha > 0 {
                        empty_column = false;
                    }
                    y += 1;
                }
                if !empty_column {
                    break;
                }
                x -= 1;
            }
            if i == b' ' as i32 {
                x = 4 - 2;
            }
            let idx = i as usize;
            self.char_widths[idx] = x + 2;
            self.fchar_widths[idx] = (x + 2) as f32;
        }
    }

    /// 源 `Font::buildChar`（`Font.cpp:361-377`）：字形四边形（s = 7.99，UV / 128）。
    pub fn build_char(&self, t: &mut Tesselator, i: u8, x: f32, y: f32) {
        let ix = ((i & 15) as i32 * 8) as f32;
        let iy = ((i >> 4) as i32 * 8) as f32;
        let s = 7.99f32;
        let uo = 0.0f32 / 128.0f32;
        let vo = 0.0f32 / 128.0f32;

        t.vertex_uv(x, y + s, 0.0, ix / 128.0f32 + uo, (iy + s) / 128.0f32 + vo);
        t.vertex_uv(
            x + s,
            y + s,
            0.0,
            (ix + s) / 128.0f32 + uo,
            (iy + s) / 128.0f32 + vo,
        );
        t.vertex_uv(x + s, y, 0.0, (ix + s) / 128.0f32 + uo, iy / 128.0f32 + vo);
        t.vertex_uv(x, y, 0.0, ix / 128.0f32 + uo, iy / 128.0f32 + vo);
    }

    /// 源 `Font::drawSlow`（`Font.cpp:323-358`）的顶点生成部分。
    pub fn draw_slow(
        &self,
        t: &mut Tesselator,
        s: &str,
        x: f32,
        y: f32,
        color: i32,
        darken: bool,
    ) -> Vec<Vertex> {
        self.draw_slow_bytes(t, s.as_bytes(), x, y, color, darken)
    }

    /// 字节版：源 `Font::drawSlow(const char*)`（字符串含非 UTF-8 字节，如 `(char)157`）。
    #[allow(clippy::too_many_arguments)]
    pub fn draw_slow_bytes(
        &self,
        t: &mut Tesselator,
        bytes: &[u8],
        x: f32,
        y: f32,
        color: i32,
        darken: bool,
    ) -> Vec<Vertex> {
        let mut color = color;
        if darken {
            let old_alpha = color & 0xff00_0000u32 as i32;
            color = (color & 0x00fc_fcfc) >> 2;
            color = color.wrapping_add(old_alpha);
        }

        t.begin_quads();
        // 源 `0xff000000` 是 unsigned 字面量 → 与 int 按位与后为无符号，右移是**逻辑右移**
        let mut alpha = ((0xff00_0000u32 & color as u32) >> 24) as i32;
        if alpha == 0 {
            alpha = 0xff;
        }
        t.color_rgba(
            (color >> 16) & 0xff,
            (color >> 8) & 0xff,
            color & 0xff,
            alpha,
        );

        t.add_offset(x, y, 0.0);
        let mut x_offset = 0.0f32;
        let mut y_offset = 0.0f32;

        for &ch in bytes {
            if ch == b'\n' {
                x_offset = 0.0;
                y_offset += self.line_height as f32;
            } else {
                self.build_char(t, ch, x_offset, y_offset);
                x_offset += self.fchar_widths[ch as usize];
            }
        }

        let verts = t.end();
        t.add_offset(-x, -y, 0.0);
        verts
    }

    /// 源 `Font::drawShadow`（`Font.cpp:130-143`）：先画 (x+1,y+1) 的暗影，再画本体。
    pub fn draw_shadow_slow(
        &self,
        t: &mut Tesselator,
        s: &str,
        x: f32,
        y: f32,
        color: i32,
    ) -> Vec<Vertex> {
        let mut out = self.draw_slow(t, s, x + 1.0, y + 1.0, color, true);
        let body = self.draw_slow(t, s, x, y, color, false);
        out.extend(body);
        out
    }

    /// 字节版 `width`（源字符串含非 UTF-8 字节时使用）。
    pub fn width_bytes(&self, bytes: &[u8]) -> i32 {
        let mut max_len = 0i32;
        let mut len = 0i32;
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == 0xc2 || bytes[i] == 0xa7 {
                i += 1;
            } else if bytes[i] == b'\n' {
                if len > max_len {
                    max_len = len;
                }
                len = 0;
            } else {
                len += self.char_widths[bytes[i] as usize];
            }
            i += 1;
        }
        max_len.max(len)
    }

    /// 源 `Font::width`（`Font.cpp:307-336`）：按 `\n` 取行最大宽度；`§` 跳过下一字符。
    pub fn width(&self, s: &str) -> i32 {
        let mut max_len = 0i32;
        let mut len = 0i32;
        let bytes = s.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == 0xc2 || bytes[i] == 0xa7 {
                i += 1;
            } else if bytes[i] == b'\n' {
                if len > max_len {
                    max_len = len;
                }
                len = 0;
            } else {
                len += self.char_widths[bytes[i] as usize];
            }
            i += 1;
        }
        max_len.max(len)
    }

    /// 源 `Font::height`（`Font.cpp:338-349`）：行数 × `lineHeight`。
    pub fn height(&self, s: &str) -> i32 {
        let mut h = 0i32;
        let mut has_line = false;
        for &b in s.as_bytes() {
            if b == b'\n' {
                has_line = true;
            } else {
                if has_line {
                    h += self.line_height;
                }
                has_line = false;
            }
        }
        h
    }

    /// 源 `Font::sanitize`（`Font.cpp:351-365`）：去掉 `§` 及其后一字符。
    pub fn sanitize(s: &str) -> String {
        let bytes = s.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == 0xc2 || bytes[i] == 0xa7 {
                i += 2;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}
