//! 模型几何层（源 `cpp/handheld/src/client/model/geom`）。
//!
//! 对应 `VertexPT` / `PolygonQuad` / `Cube` / `ModelPart` 的**纯数据 tesselation**。
//! 所有 GPU/VBO 调用不在本模块；`compile` 只向 Tesselator 累积顶点并返回数组。
//!
//! # 范围（PORT-RENDER-013）
//!
//! - `VertexPT`：位置 + UV + `remap`
//! - `PolygonQuad`：三种构造（指针 / 整数UV / 浮点UV）+ `render` / `mirror` / `flip_normal`
//! - `Cube`：8 顶点 + 6 面 UV remap + mirror 交换
//! - `ModelPart`：addBox / addChild / compile（headless 顶点累积）
//!
//! `ModelPart::render` 的矩阵栈 / 旋转（glPushMatrix / glRotatef）为后续卡（PORT-RENDER-014）。
use crate::tesselator::Tesselator;
use crate::transform::{Mat4, TransformStack};
use mc_core::mth;
use mc_world::phys::vec3::Vec3;
/// 源 `VertexPT`（`Vertex.h:7-29`）：位置 + UV。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VertexPT {
    pub pos: Vec3,
    pub u: f32,
    pub v: f32,
}
impl VertexPT {
    pub fn new(x: f32, y: f32, z: f32, u: f32, v: f32) -> Self {
        VertexPT {
            pos: Vec3::new(x, y, z),
            u,
            v,
        }
    }

    /// 源 `remap(u, v)`：位置不变，替换 UV。
    pub fn remap(&self, u: f32, v: f32) -> Self {
        VertexPT {
            pos: self.pos,
            u,
            v,
        }
    }
}
/// 源 `PolygonQuad`（`Polygon.h:9-27`）：一个四边形面。
#[derive(Debug, Clone, Copy)]
pub struct PolygonQuad {
    pub vertices: [VertexPT; 4],
    flip_normal: bool,
}
impl PolygonQuad {
    /// 源 `PolygonQuad(VertexPT* v0..v3)`：直接拷贝顶点，`_flipNormal = false`。
    pub fn new(v0: VertexPT, v1: VertexPT, v2: VertexPT, v3: VertexPT) -> Self {
        PolygonQuad {
            vertices: [v0, v1, v2, v3],
            flip_normal: false,
        }
    }

    /// 源 `PolygonQuad(v0..v3, int uu0, int vv0, int uu1, int vv1)`
    /// （`Polygon.cpp:14-24`）：整数纹理坐标 + 64/32 归一化 + 防溢常量。
    #[allow(clippy::too_many_arguments)]
    pub fn new_int_uv(
        v0: VertexPT,
        v1: VertexPT,
        v2: VertexPT,
        v3: VertexPT,
        uu0: i32,
        vv0: i32,
        uu1: i32,
        vv1: i32,
    ) -> Self {
        #[allow(non_upper_case_globals)]
        const us: f32 = -0.002f32 / 64.0f32;
        #[allow(non_upper_case_globals)]
        const vs: f32 = -0.002f32 / 32.0f32;
        PolygonQuad {
            vertices: [
                v0.remap(uu1 as f32 / 64.0f32 - us, vv0 as f32 / 32.0f32 + vs),
                v1.remap(uu0 as f32 / 64.0f32 + us, vv0 as f32 / 32.0f32 + vs),
                v2.remap(uu0 as f32 / 64.0f32 + us, vv1 as f32 / 32.0f32 - vs),
                v3.remap(uu1 as f32 / 64.0f32 - us, vv1 as f32 / 32.0f32 - vs),
            ],
            flip_normal: false,
        }
    }

    /// 源 `PolygonQuad(v0..v3, float uu0, float vv0, float uu1, float vv1)`
    /// （`Polygon.cpp:26-34`）：浮点纹理坐标，直接 remap。
    #[allow(clippy::too_many_arguments)]
    pub fn new_f32_uv(
        v0: VertexPT,
        v1: VertexPT,
        v2: VertexPT,
        v3: VertexPT,
        uu0: f32,
        vv0: f32,
        uu1: f32,
        vv1: f32,
    ) -> Self {
        PolygonQuad {
            vertices: [
                v0.remap(uu1, vv0),
                v1.remap(uu0, vv0),
                v2.remap(uu0, vv1),
                v3.remap(uu1, vv1),
            ],
            flip_normal: false,
        }
    }

    /// 源 `mirror()`（`Polygon.cpp:36-43`）：逆序交换 4 个顶点。
    pub fn mirror(&mut self) {
        for i in 0..2 {
            let j = 3 - i;
            self.vertices.swap(i, j);
        }
    }

    /// 源 `flipNormal()`（`Polygon.cpp:52-55`）。
    pub fn flip_normal(&mut self) {
        self.flip_normal = true;
    }

    /// 源 `render(Tesselator& t, float scale)`（`Polygon.cpp:45-50`）。
    pub fn render(&self, t: &mut Tesselator, scale: f32) {
        for v in &self.vertices {
            t.vertex_uv(v.pos.x * scale, v.pos.y * scale, v.pos.z * scale, v.u, v.v);
        }
    }
}
/// 源 `Cube`（`Cube.h:11-29`）：8 顶点 + 6 面，由 ModelPart 构造。
#[derive(Debug, Clone)]
pub struct Cube {
    pub vertices: [VertexPT; 8],
    pub polygons: [PolygonQuad; 6],
}
impl Cube {
    /// 源 `Cube(ModelPart* modelPart, xTexOffs, yTexOffs, x0, y0, z0, w, h, d, g)`
    /// （`Cube.cpp:7-64`）。
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mirror: bool,
        x_tex_offs: i32,
        y_tex_offs: i32,
        x0: f32,
        y0: f32,
        z0: f32,
        w: i32,
        h: i32,
        d: i32,
        g: f32,
    ) -> Self {
        let x1 = x0 + w as f32;
        let y1 = y0 + h as f32;
        let z1 = z0 + d as f32;

        let mut x0 = x0 - g;
        let y0 = y0 - g;
        let z0 = z0 - g;
        let mut x1 = x1 + g;
        let y1 = y1 + g;
        let z1 = z1 + g;

        if mirror {
            std::mem::swap(&mut x1, &mut x0);
        }

        // 顶点：z0 面 (u0..u3) 在前，z1 面 (l0..l3) 在后（Cube.cpp:32-40）。
        let u0 = VertexPT::new(x0, y0, z0, 0.0, 0.0);
        let u1 = VertexPT::new(x1, y0, z0, 0.0, 8.0);
        let u2 = VertexPT::new(x1, y1, z0, 8.0, 8.0);
        let u3 = VertexPT::new(x0, y1, z0, 8.0, 0.0);
        let l0 = VertexPT::new(x0, y0, z1, 0.0, 0.0);
        let l1 = VertexPT::new(x1, y0, z1, 0.0, 8.0);
        let l2 = VertexPT::new(x1, y1, z1, 8.0, 8.0);
        let l3 = VertexPT::new(x0, y1, z1, 8.0, 0.0);

        // 六面 UV remap（Cube.cpp:53-58），uv 顺序见 new_int_uv。
        let mut polygons = [
            PolygonQuad::new_int_uv(
                l1,
                u1,
                u2,
                l2,
                x_tex_offs + d + w,
                y_tex_offs + d,
                x_tex_offs + d + w + d,
                y_tex_offs + d + h,
            ), // Right
            PolygonQuad::new_int_uv(
                u0,
                l0,
                l3,
                u3,
                x_tex_offs,
                y_tex_offs + d,
                x_tex_offs + d,
                y_tex_offs + d + h,
            ), // Left
            PolygonQuad::new_int_uv(
                l1,
                l0,
                u0,
                u1,
                x_tex_offs + d,
                y_tex_offs,
                x_tex_offs + d + w,
                y_tex_offs + d,
            ), // Up
            PolygonQuad::new_int_uv(
                u2,
                u3,
                l3,
                l2,
                x_tex_offs + d + w,
                y_tex_offs + d,
                x_tex_offs + d + w + w,
                y_tex_offs,
            ), // Down
            PolygonQuad::new_int_uv(
                u1,
                u0,
                u3,
                u2,
                x_tex_offs + d,
                y_tex_offs + d,
                x_tex_offs + d + w,
                y_tex_offs + d + h,
            ), // Front
            PolygonQuad::new_int_uv(
                l0,
                l1,
                l2,
                l3,
                x_tex_offs + d + w + d,
                y_tex_offs + d,
                x_tex_offs + d + w + d + w,
                y_tex_offs + d + h,
            ), // Back
        ];

        if mirror {
            for p in polygons.iter_mut() {
                p.mirror();
            }
        }

        Cube {
            vertices: [u0, u1, u2, u3, l0, l1, l2, l3],
            polygons,
        }
    }

    /// 源 `Cube::compile(Tesselator& t, float scale)`（`Cube.cpp:66-70`）。
    pub fn compile(&self, t: &mut Tesselator, scale: f32) {
        for p in &self.polygons {
            p.render(t, scale);
        }
    }
}
/// 源 `ModelPart`（`ModelPart.h`）的纯数据版本。
#[derive(Debug, Clone)]
pub struct ModelPart {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    pub z_rot: f32,
    pub mirror: bool,
    pub visible: bool,
    pub cubes: Vec<Cube>,
    pub children: Vec<ModelPart>,
    /// 源 `xTexSize`/`yTexSize`（`ModelPart.cpp:45-46`，默认 64/32）。
    pub x_tex_size: f32,
    pub y_tex_size: f32,
    x_tex_offs: i32,
    y_tex_offs: i32,
}
impl ModelPart {
    pub fn new(x_tex_offs: i32, y_tex_offs: i32) -> Self {
        ModelPart {
            id: String::new(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_rot: 0.0,
            y_rot: 0.0,
            z_rot: 0.0,
            mirror: false,
            visible: true,
            cubes: Vec::new(),
            children: Vec::new(),
            x_tex_size: 64.0,
            y_tex_size: 32.0,
            x_tex_offs,
            y_tex_offs,
        }
    }

    /// 源 `setTexSize(xs, ys)`（`ModelPart.cpp:212-216`）。
    pub fn set_tex_size(&mut self, xs: f32, ys: f32) {
        self.x_tex_size = xs;
        self.y_tex_size = ys;
    }

    /// 源 `texOffs(x, y)`（`ModelPart.cpp:218-222`）：链式调用。
    pub fn tex_offs(&mut self, x: i32, y: i32) -> &mut Self {
        self.x_tex_offs = x;
        self.y_tex_offs = y;
        self
    }

    /// 源 `tex_offs` 的只读访问（golden 对拍用）。
    pub fn tex_off(&self) -> (i32, i32) {
        (self.x_tex_offs, self.y_tex_offs)
    }

    /// 源 `mimic(const ModelPart* o)`（`ModelPart.cpp:224-232`）：仅同步变换。
    pub fn mimic(&mut self, other: &ModelPart) {
        self.x = other.x;
        self.y = other.y;
        self.z = other.z;
        self.x_rot = other.x_rot;
        self.y_rot = other.y_rot;
        self.z_rot = other.z_rot;
    }

    pub fn set_pos(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
    }

    pub fn add_child(&mut self, child: ModelPart) {
        self.children.push(child);
    }

    /// 源 `addBox(x0, y0, z0, w, h, d)`（`ModelPart.cpp:75-78`）：g = 0。
    pub fn add_box(&mut self, x0: f32, y0: f32, z0: f32, w: i32, h: i32, d: i32) {
        self.cubes.push(Cube::new(
            self.mirror,
            self.x_tex_offs,
            self.y_tex_offs,
            x0,
            y0,
            z0,
            w,
            h,
            d,
            0.0,
        ));
    }

    /// 源 `addBox(x0, y0, z0, w, h, d, g)`（`ModelPart.cpp:80-82`）。
    #[allow(clippy::too_many_arguments)]
    pub fn add_box_g(&mut self, x0: f32, y0: f32, z0: f32, w: i32, h: i32, d: i32, g: f32) {
        self.cubes.push(Cube::new(
            self.mirror,
            self.x_tex_offs,
            self.y_tex_offs,
            x0,
            y0,
            z0,
            w,
            h,
            d,
            g,
        ));
    }

    pub fn set_mirror(&mut self, mirror: bool) {
        self.mirror = mirror;
    }

    /// 源 `ModelPart::compile(float scale)`（`ModelPart.cpp:182-201`）的 headless 版本。
    ///
    /// 累积所有 cube 的顶点到 `t`，返回输出顶点数组。
    pub fn compile(&self, t: &mut Tesselator, scale: f32) -> Vec<crate::tesselator::Vertex> {
        t.begin_quads();
        t.color_rgba(255, 255, 255, 255);
        for cube in &self.cubes {
            cube.compile(t, scale);
        }
        t.end()
    }
}
impl ModelPart {
    /// 源 `ModelPart::render(float scale)`（`ModelPart.cpp:97-141`）的轨迹版本。
    ///
    /// 分支顺序与源一致：有旋转 → push/translate/rotate(z,y,x)/draw/子树/pop；
    /// 仅平移 → translate/draw/子树/**反向 translate**；否则 draw/子树。
    pub fn render_traced(&self, scale: f32, stack: &mut TransformStack) {
        self.render_traced_id(&self.id, scale, stack);
    }

    /// 同 `render_traced`，但 draw 的标识用调用方给定的部件名。
    pub fn render_traced_id(&self, id: &str, scale: f32, stack: &mut TransformStack) {
        if !self.visible {
            return;
        }
        if self.x_rot != 0.0 || self.y_rot != 0.0 || self.z_rot != 0.0 {
            stack.push();
            stack.translate(self.x * scale, self.y * scale, self.z * scale);
            if self.z_rot != 0.0 {
                stack.rotate(self.z_rot * mth::RADDEG, 0.0, 0.0, 1.0);
            }
            if self.y_rot != 0.0 {
                stack.rotate(self.y_rot * mth::RADDEG, 0.0, 1.0, 0.0);
            }
            if self.x_rot != 0.0 {
                stack.rotate(self.x_rot * mth::RADDEG, 1.0, 0.0, 0.0);
            }
            stack.record_draw(id);
            for c in &self.children {
                c.render_traced(scale, stack);
            }
            stack.pop();
        } else if self.x != 0.0 || self.y != 0.0 || self.z != 0.0 {
            stack.translate(self.x * scale, self.y * scale, self.z * scale);
            stack.record_draw(id);
            for c in &self.children {
                c.render_traced(scale, stack);
            }
            stack.translate(-self.x * scale, -self.y * scale, -self.z * scale);
        } else {
            stack.record_draw(id);
            for c in &self.children {
                c.render_traced(scale, stack);
            }
        }
    }

    /// 源 `ModelPart::renderRollable(float scale)`（`ModelPart.cpp:144-160`）：
    /// 旋转顺序 y→x→z，且**不渲染 children**。
    pub fn render_rollable_traced(&self, scale: f32, stack: &mut TransformStack) {
        if !self.visible {
            return;
        }
        stack.push();
        stack.translate(self.x * scale, self.y * scale, self.z * scale);
        if self.y_rot != 0.0 {
            stack.rotate(self.y_rot * mth::RADDEG, 0.0, 1.0, 0.0);
        }
        if self.x_rot != 0.0 {
            stack.rotate(self.x_rot * mth::RADDEG, 1.0, 0.0, 0.0);
        }
        if self.z_rot != 0.0 {
            stack.rotate(self.z_rot * mth::RADDEG, 0.0, 0.0, 1.0);
        }
        stack.record_draw(&self.id);
        stack.pop();
    }

    /// 源 `ModelPart::translateTo(float scale)`（`ModelPart.cpp:163-179`）：
    /// 只改矩阵栈、不 draw、不 push/pop。
    pub fn translate_to_traced(&self, scale: f32, stack: &mut TransformStack) {
        if !self.visible {
            return;
        }
        if self.x_rot != 0.0 || self.y_rot != 0.0 || self.z_rot != 0.0 {
            stack.translate(self.x * scale, self.y * scale, self.z * scale);
            if self.z_rot != 0.0 {
                stack.rotate(self.z_rot * mth::RADDEG, 0.0, 0.0, 1.0);
            }
            if self.y_rot != 0.0 {
                stack.rotate(self.y_rot * mth::RADDEG, 0.0, 1.0, 0.0);
            }
            if self.x_rot != 0.0 {
                stack.rotate(self.x_rot * mth::RADDEG, 1.0, 0.0, 0.0);
            }
        } else if self.x != 0.0 || self.y != 0.0 || self.z != 0.0 {
            stack.translate(self.x * scale, self.y * scale, self.z * scale);
        }
    }

    /// 源 `ModelPart::renderHorrible(float scale)`（`ModelPart.cpp:234-260`）：
    /// 用 `drawSlow`（不走编译缓存），且**不渲染 children**。
    pub fn render_horrible_traced(&self, scale: f32, stack: &mut TransformStack) {
        if !self.visible {
            return;
        }
        if self.x_rot != 0.0 || self.y_rot != 0.0 || self.z_rot != 0.0 {
            stack.push();
            stack.translate(self.x * scale, self.y * scale, self.z * scale);
            if self.z_rot != 0.0 {
                stack.rotate(self.z_rot * mth::RADDEG, 0.0, 0.0, 1.0);
            }
            if self.y_rot != 0.0 {
                stack.rotate(self.y_rot * mth::RADDEG, 0.0, 1.0, 0.0);
            }
            if self.x_rot != 0.0 {
                stack.rotate(self.x_rot * mth::RADDEG, 1.0, 0.0, 0.0);
            }
            stack.record_draw_slow(&self.id);
            stack.pop();
        } else if self.x != 0.0 || self.y != 0.0 || self.z != 0.0 {
            stack.translate(self.x * scale, self.y * scale, self.z * scale);
            stack.record_draw_slow(&self.id);
            stack.translate(-self.x * scale, -self.y * scale, -self.z * scale);
        } else {
            stack.record_draw_slow(&self.id);
        }
    }

    /// 遍历渲染并在每个 draw 点回调（几何烘焙入口，PORT-RENDER-021）。
    ///
    /// 分支结构与 `render_traced_id` 一致：旋转 → push/translate/rotate(z,y,x)/draw/子树/pop；
    /// 仅平移 → translate/draw/子树/反向 translate；否则 draw/子树。
    /// 区别只是把「记录矩阵」换成「交出当前栈顶矩阵供调用方烘焙顶点」。
    pub fn render_with_hook<F>(
        &self,
        id: &str,
        scale: f32,
        stack: &mut TransformStack,
        on_draw: &mut F,
    ) where
        F: FnMut(&str, &Mat4, &ModelPart),
    {
        if !self.visible {
            return;
        }
        if self.x_rot != 0.0 || self.y_rot != 0.0 || self.z_rot != 0.0 {
            stack.push();
            stack.translate(self.x * scale, self.y * scale, self.z * scale);
            if self.z_rot != 0.0 {
                stack.rotate(self.z_rot * mth::RADDEG, 0.0, 0.0, 1.0);
            }
            if self.y_rot != 0.0 {
                stack.rotate(self.y_rot * mth::RADDEG, 0.0, 1.0, 0.0);
            }
            if self.x_rot != 0.0 {
                stack.rotate(self.x_rot * mth::RADDEG, 1.0, 0.0, 0.0);
            }
            on_draw(id, stack.current(), self);
            for c in &self.children {
                c.render_with_hook(&c.id, scale, stack, on_draw);
            }
            stack.pop();
        } else if self.x != 0.0 || self.y != 0.0 || self.z != 0.0 {
            stack.translate(self.x * scale, self.y * scale, self.z * scale);
            on_draw(id, stack.current(), self);
            for c in &self.children {
                c.render_with_hook(&c.id, scale, stack, on_draw);
            }
            stack.translate(-self.x * scale, -self.y * scale, -self.z * scale);
        } else {
            on_draw(id, stack.current(), self);
            for c in &self.children {
                c.render_with_hook(&c.id, scale, stack, on_draw);
            }
        }
    }
}
