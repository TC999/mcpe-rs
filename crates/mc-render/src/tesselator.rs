//! 顶点累积器（源 `cpp/handheld/src/client/renderer/Tesselator`）。
//!
//! # 范围
//!
//! 只移植**纯数据部分**：顶点累积、四边形→三角形展开、颜色打包、缩放/偏移。
//! 所有 GPU 调用（`glBufferData` / `glDrawArrays`）不在本模块，
//! `end()` 只返回顶点数组，由 wgpu 后端消费。
//!
//! # 与源的关键差异
//!
//! - 源用全局单例 `Tesselator::instance`，本实现由调用方持有实例
//! - 源 `_varray` 预分配且无边界检查，本实现用 `Vec` 自动增长

/// 源 `VertexDeclPTC`（`VertecDecl.h:4-10`）。
///
/// 6 个 f32 = 24 字节。注意源结构体里**没有** `normal` 字段
/// （`Tesselator.cpp:299-301` 已注释掉），虽然 `hasNormal` 标志仍在。
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub u: f32,
    pub v: f32,
    /// ABGR 打包（源 `Tesselator.cpp:208`）。
    pub color: u32,
}

impl Default for Vertex {
    fn default() -> Self {
        Vertex {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            u: 0.0,
            v: 0.0,
            color: 0,
        }
    }
}

/// 顶点组装模式。
///
/// 源用 GL 常量（`GL_QUADS` = 7 等）。本实现只区分「四边形」与「其他」，
/// 因为只有四边形模式有展开逻辑（`Tesselator.cpp:263`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `GL_QUADS`：每 4 个输入顶点展开为 6 个输出顶点。
    Quads,
    /// 其他模式：输入顶点直接追加，不展开。
    Other,
}

/// 顶点累积器。
#[derive(Debug, Clone)]
pub struct Tesselator {
    varray: Vec<Vertex>,
    vertices: i32,

    xo: f32,
    yo: f32,
    zo: f32,
    u: f32,
    v: f32,
    color: u32,
    sx: f32,
    sy: f32,

    has_color: bool,
    has_texture: bool,
    has_normal: bool,
    no_color: bool,
    void_begin_end: bool,

    /// 输出顶点索引（源 `p`）。
    p: usize,
    /// 输入顶点计数（源 `count`）——注意与 `p` 不同！
    count: i32,

    tesselating: bool,
    mode: Mode,
}

impl Default for Tesselator {
    fn default() -> Self {
        Self::new()
    }
}

impl Tesselator {
    /// 对应源构造器（`Tesselator.cpp:10-41`）的字段初值。
    pub fn new() -> Self {
        Tesselator {
            varray: Vec::new(),
            vertices: 0,
            xo: 0.0,
            yo: 0.0,
            zo: 0.0,
            u: 0.0,
            v: 0.0,
            color: 0,
            sx: 1.0,
            sy: 1.0,
            has_color: false,
            has_texture: false,
            has_normal: false,
            no_color: false,
            void_begin_end: false,
            p: 0,
            count: 0,
            tesselating: false,
            mode: Mode::Quads,
        }
    }

    /// 源 `clear()`（`Tesselator.cpp:56-63`）。
    pub fn clear(&mut self) {
        self.vertices = 0;
        self.count = 0;
        self.p = 0;
        self.void_begin_end = false;
    }

    /// 源 `begin(int mode)`（`Tesselator.cpp:141-159`）。
    ///
    /// **注意**：已在 tessellating 时直接返回（源打日志后 return）。
    /// 且会重置 `hasColor/hasTexture/hasNormal/_noColor`。
    pub fn begin(&mut self, mode: Mode) {
        if self.tesselating || self.void_begin_end {
            return;
        }
        self.tesselating = true;
        self.clear();
        self.mode = mode;
        self.has_normal = false;
        self.has_color = false;
        self.has_texture = false;
        self.no_color = false;
    }

    /// 源 `begin()`（`Tesselator.cpp:161-164`）：默认四边形模式。
    pub fn begin_quads(&mut self) {
        self.begin(Mode::Quads);
    }

    /// 结束累积并取走顶点数组（对应源 `end()` 的**数据部分**）。
    ///
    /// 源在 `end()` 里会 `clear()` 并上传 GPU；
    /// 这里只做 `clear()` 并返回数组。
    pub fn end(&mut self) -> Vec<Vertex> {
        if !self.tesselating || self.void_begin_end {
            return Vec::new();
        }
        self.tesselating = false;
        let out = std::mem::take(&mut self.varray);
        self.clear();
        out
    }

    /// 当前累积的顶点数（源 `vertices`）。
    pub fn vertex_count(&self) -> i32 {
        self.vertices
    }

    /// 源 `getColor()`（`Tesselator.cpp:173-175`）。
    pub fn get_color(&self) -> u32 {
        self.color
    }

    /// 源 `color(int r, int g, int b, int a)`（`Tesselator.cpp:192-212`）。
    ///
    /// 钳位到 [0,255] 后打包为 **ABGR**（`a<<24 | b<<16 | g<<8 | r`）。
    pub fn color_rgba(&mut self, r: i32, g: i32, b: i32, a: i32) {
        if self.no_color {
            return;
        }
        let r = r.clamp(0, 255);
        let g = g.clamp(0, 255);
        let b = b.clamp(0, 255);
        let a = a.clamp(0, 255);
        self.has_color = true;
        self.color = ((a as u32) << 24) | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32);
    }

    /// 源 `color(int r, int g, int b)`：alpha 默认 255。
    pub fn color_rgb(&mut self, r: i32, g: i32, b: i32) {
        self.color_rgba(r, g, b, 255);
    }

    /// 源 `color(float r, float g, float b, float a)`（`Tesselator.cpp:182-185`）。
    ///
    /// **注意**：源用 C 风格 `(int)(v * 255)` **截断**，不是四舍五入。
    /// 例如 `0.999f * 255 = 254.745` 截断为 254（不是 255）。
    pub fn color_f32(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.color_rgba(
            (r * 255.0) as i32,
            (g * 255.0) as i32,
            (b * 255.0) as i32,
            (a * 255.0) as i32,
        );
    }

    /// 源 `color(float r, float g, float b)`（`Tesselator.cpp:177-180`）：alpha 默认 255。
    pub fn color_f32_rgb(&mut self, r: f32, g: f32, b: f32) {
        self.color_rgba(
            (r * 255.0) as i32,
            (g * 255.0) as i32,
            (b * 255.0) as i32,
            255,
        );
    }

    /// 源 `color(int c)`（`Tesselator.cpp:219-225`）：从 RGB 整数解包。
    ///
    /// 注意：源把 `c` 当作 **RGB**（`r=(c>>16)&255` 等），alpha 固定 255。
    pub fn color_rgb_packed(&mut self, c: i32) {
        let r = (c >> 16) & 255;
        let g = (c >> 8) & 255;
        let b = c & 255;
        self.color_rgb(r, g, b);
    }

    /// 源 `color(int c, int alpha)`（`Tesselator.cpp:235-241`）。
    pub fn color_rgb_packed_alpha(&mut self, c: i32, alpha: i32) {
        let r = (c >> 16) & 255;
        let g = (c >> 8) & 255;
        let b = c & 255;
        self.color_rgba(r, g, b, alpha);
    }

    /// 源 `colorABGR(int c)`（`Tesselator.cpp:228-233`）：直接写位模式。
    pub fn color_abgr(&mut self, c: u32) {
        if self.no_color {
            return;
        }
        self.has_color = true;
        self.color = c;
    }

    /// 源 `tex(float u, float v)`（`Tesselator.cpp:166-171`）。
    pub fn tex(&mut self, u: f32, v: f32) {
        self.has_texture = true;
        self.u = u;
        self.v = v;
    }

    /// 源 `normal(float x, float y, float z)`。
    ///
    /// 源只置 `hasNormal = true`，不写顶点字段（`Tesselator.cpp:299-301` 已注释）。
    pub fn normal(&mut self, _x: f32, _y: f32, _z: f32) {
        self.has_normal = true;
    }

    /// 源 `scale2d(float sx, float sy)`（`Tesselator.cpp:249-252`）。
    ///
    /// **累乘**，不是赋值。
    pub fn scale2d(&mut self, sx: f32, sy: f32) {
        self.sx *= sx;
        self.sy *= sy;
    }

    /// 源 `resetScale()`（`Tesselator.cpp:254-256`）。
    pub fn reset_scale(&mut self) {
        self.sx = 1.0;
        self.sy = 1.0;
    }

    /// 源 `offset(float xo, float yo, float zo)`：**赋值**。
    pub fn offset(&mut self, xo: f32, yo: f32, zo: f32) {
        self.xo = xo;
        self.yo = yo;
        self.zo = zo;
    }

    /// 源 `addOffset(float x, float y, float z)`：**累加**。
    pub fn add_offset(&mut self, x: f32, y: f32, z: f32) {
        self.xo += x;
        self.yo += y;
        self.zo += z;
    }

    /// 源 `noColor()`：后续 `color*` 调用全部被忽略。
    pub fn no_color(&mut self) {
        self.no_color = true;
    }

    /// 源 `enableColor()`。
    pub fn enable_color(&mut self) {
        self.no_color = false;
    }

    /// 源 `voidBeginAndEndCalls(bool)`。
    pub fn void_begin_and_end_calls(&mut self, do_void: bool) {
        self.void_begin_end = do_void;
    }

    /// 源 `isOverridden()`。
    pub fn is_overridden(&self) -> bool {
        self.void_begin_end
    }

    /// 源 `vertexUV`（`Tesselator.cpp:243-247`）：先 `tex` 再 `vertex`。
    pub fn vertex_uv(&mut self, x: f32, y: f32, z: f32, u: f32, v: f32) {
        self.tex(u, v);
        self.vertex(x, y, z);
    }

    /// 源 `vertex(float x, float y, float z)`（`Tesselator.cpp:258-309`）。
    ///
    /// # 四边形展开（本模块核心）
    ///
    /// 每第 4 个输入顶点到达时（`count & 3 == 0`），先复制前两个顶点，
    /// 再写入当前顶点。输入 `v0 v1 v2 v3` 输出 `v0 v1 v2 v0 v1 v3`：
    ///
    /// ```text
    /// 三角形 1 = (v0, v1, v2)
    /// 三角形 2 = (v0, v1, v3)
    /// ```
    ///
    /// # 三个易错点
    ///
    /// 1. `offs = 3 - i`：i=0 取 `p-3`（v0），i=1 取 `p-2`（v1）
    /// 2. `z` **不乘** `_sx/_sy`（源刻意如此，2D 缩放不影响深度）
    /// 3. 复制发生在写入当前顶点**之前**
    pub fn vertex(&mut self, x: f32, y: f32, z: f32) {
        self.count += 1;

        if self.mode == Mode::Quads && (self.count & 3) == 0 {
            for i in 0..2 {
                let offs = 3 - i;
                let src = self.varray[self.p - offs];
                let mut dst = Vertex::default();
                if self.has_texture {
                    dst.u = src.u;
                    dst.v = src.v;
                }
                if self.has_color {
                    dst.color = src.color;
                }
                dst.x = src.x;
                dst.y = src.y;
                dst.z = src.z;
                self.push_vertex(dst);
            }
        }

        let mut vertex = Vertex::default();
        if self.has_texture {
            vertex.u = self.u;
            vertex.v = self.v;
        }
        if self.has_color {
            vertex.color = self.color;
        }
        vertex.x = self.sx * (x + self.xo);
        vertex.y = self.sy * (y + self.yo);
        // 源：vertex.z = z + zo —— **不乘缩放**
        vertex.z = z + self.zo;
        self.push_vertex(vertex);
    }

    /// 追加一个顶点并推进输出索引（源 `++p; ++vertices;`）。
    fn push_vertex(&mut self, v: Vertex) {
        if self.p < self.varray.len() {
            self.varray[self.p] = v;
        } else {
            self.varray.push(v);
        }
        self.p += 1;
        self.vertices += 1;
    }
}
