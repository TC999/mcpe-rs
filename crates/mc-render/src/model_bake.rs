//! 模型几何烘焙：变换栈 × ModelPart 顶点 → 世界空间顶点（PORT-RENDER-021）。
//!
//! 源在 GLES 路径下先用 `ModelPart::compile` 把几何编译进 VBO（局部坐标，已乘
//! `1/16` 等 `scale`），绘制时由固定管线的模型视图矩阵（`glPushMatrix/glTranslatef/`
//! `glRotatef/glScalef`）完成变换。本模块把这两步合并：按 `ModelPart::render` 的
//! 分支遍历（PORT-RENDER-017 的 `TransformStack`），在每个 `draw` 点取当前栈顶矩阵，
//! 把该部件的局部顶点烘焙成**世界空间顶点**，供 wgpu 直接上传。
//!
//! 顶点 UV 与 ABGR 颜色原样透传：矩阵只作用于位置。

use crate::model::ModelPart;
use crate::tesselator::{Tesselator, Vertex};
use crate::transform::{Mat4, TransformStack};

/// 用列主序矩阵变换顶点位置（源固定管线的模型视图变换）。
///
/// `m[col * 4 + row]`，平移在 `m[12..14]`；`u`/`v`/`color` 原样保留。
pub fn transform_vertex(m: &Mat4, v: &Vertex) -> Vertex {
    let mut out = *v;
    out.x = m[0] * v.x + m[4] * v.y + m[8] * v.z + m[12];
    out.y = m[1] * v.x + m[5] * v.y + m[9] * v.z + m[13];
    out.z = m[2] * v.x + m[6] * v.y + m[10] * v.z + m[14];
    out
}

/// 烘焙单个部件（递归含其子树）。
///
/// 对应源 `ModelPart::render(scale)`：`compile` 产出的局部顶点逐点乘当前矩阵。
pub fn bake_part(
    part: &ModelPart,
    id: &str,
    scale: f32,
    stack: &mut TransformStack,
    out: &mut Vec<Vertex>,
) {
    part.render_with_hook(id, scale, stack, &mut |_id, m, p| {
        let mut t = Tesselator::new();
        for v in p.compile(&mut t, scale) {
            out.push(transform_vertex(m, &v));
        }
    });
}

/// 烘焙一组部件（源 `Model::render` 逐个调用 `ModelPart::render`）。
pub fn bake_parts(
    parts: &[(&'static str, &ModelPart)],
    scale: f32,
    stack: &mut TransformStack,
    out: &mut Vec<Vertex>,
) {
    for (id, part) in parts {
        bake_part(part, id, scale, stack, out);
    }
}

/// 顶点色调色：源固定管线里 `glColor4f` 与顶点色数组相乘（GL_MODULATE）。
///
/// 顶点色为 ABGR 打包，分通道乘 `tint`（0..1 浮点）后 clamp 到 `[0,255]` 再截断，
/// 口径与 `Tesselator::color(float)`（`Tesselator.cpp:177-185`）一致。
pub fn modulate_color(tint: [f32; 4], c: u32) -> u32 {
    let ch = |shift: u32, t: f32| -> u32 {
        let v = ((c >> shift) & 0xff) as f32 * t;
        v.clamp(0.0, 255.0) as u32
    };
    let r = ch(0, tint[0]);
    let g = ch(8, tint[1]);
    let b = ch(16, tint[2]);
    let a = ch(24, tint[3]);
    (a << 24) | (b << 16) | (g << 8) | r
}
