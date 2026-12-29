//! 模型变换与矩阵栈（源 `ModelPart::render/renderRollable/translateTo/renderHorrible`）。
//!
//! 对应 PORT-RENDER-017。源用 OpenGL ES 1.1 固定管线的 `glPushMatrix/glTranslatef/
//! glRotatef/glScalef`；本模块按 GL 规范定义复刻这些矩阵运算（列主序 4×4，后乘），
//! 并把每次 `draw` 时的**累计模型视图矩阵**记录到轨迹，供 golden 对拍。
//!
//! # 与源的关键点
//!
//! - 源旋转角为 `rotation * Mth::RADDEG`（弧度→度），GL 再按 `度 * DEGRAD` 转回弧度；
//! - `cos/sin` 用 `Mth::cos/sin` 查表（PORT-CORE-002 已逐位对拍），不用 libm；
//! - `render` 的旋转顺序是 z→y→x；`renderRollable` 是 y→x→z；
//! - `render` 的无旋转分支在子树渲染后**反向平移**复位（不 push/pop）。

use mc_core::mth;

/// 列主序 4×4 矩阵（`m[col * 4 + row]`，与 GL 一致）。
pub type Mat4 = [f32; 16];

pub fn identity() -> Mat4 {
    let mut m = [0.0f32; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m
}

/// `c = a * b`（列主序，先 a 后 b）。
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut c = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0f32;
            for k in 0..4 {
                sum += a[k * 4 + row] * b[col * 4 + k];
            }
            c[col * 4 + row] = sum;
        }
    }
    c
}

fn translation(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = identity();
    m[12] = x;
    m[13] = y;
    m[14] = z;
    m
}

fn scaling(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = identity();
    m[0] = x;
    m[5] = y;
    m[10] = z;
    m
}

/// GL `glRotatef(angleDeg, x, y, z)` 的旋转矩阵（规范公式，轴先归一化）。
pub fn rotation(angle_deg: f32, x: f32, y: f32, z: f32) -> Mat4 {
    let len = mth::sqrt(x * x + y * y + z * z);
    let (x, y, z) = if len != 0.0 {
        (x / len, y / len, z / len)
    } else {
        (x, y, z)
    };
    let rad = angle_deg * mth::DEGRAD;
    let c = mth::cos(rad);
    let s = mth::sin(rad);
    let ic = 1.0f32 - c;

    let mut m = identity();
    m[0] = x * x * ic + c;
    m[1] = y * x * ic + z * s;
    m[2] = z * x * ic - y * s;
    m[4] = x * y * ic - z * s;
    m[5] = y * y * ic + c;
    m[6] = z * y * ic + x * s;
    m[8] = x * z * ic + y * s;
    m[9] = y * z * ic - x * s;
    m[10] = z * z * ic + c;
    m
}

/// 变换轨迹中的一次操作。
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Push,
    Pop,
    Translate([f32; 3]),
    /// `[angle_deg, axis_x, axis_y, axis_z]`
    Rotate([f32; 4]),
    Scale([f32; 3]),
    /// `glColor4f(r,g,b,a)`（实体亮度/受伤染色）。
    Color([f32; 4]),
    /// 源 `ItemInHandRenderer::renderItem`（尚未移植，仅记录调用）。
    RenderItem,
    Draw {
        id: String,
        m: Mat4,
    },
    DrawSlow {
        id: String,
        m: Mat4,
    },
}

/// 源 `glPushMatrix/glPopMatrix` 的栈式模型视图矩阵。
#[derive(Debug, Clone)]
pub struct TransformStack {
    stack: Vec<Mat4>,
    trace: Vec<Op>,
    /// 当前 GL 颜色状态（源固定管线的 `glColor4f`；默认白）。
    color: [f32; 4],
}

impl Default for TransformStack {
    fn default() -> Self {
        Self::new()
    }
}

impl TransformStack {
    pub fn new() -> Self {
        TransformStack {
            stack: vec![identity()],
            trace: Vec::new(),
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    pub fn current(&self) -> &Mat4 {
        self.stack.last().expect("矩阵栈非空")
    }

    pub fn trace(&self) -> &[Op] {
        &self.trace
    }

    pub fn push(&mut self) {
        let top = *self.current();
        self.stack.push(top);
        self.trace.push(Op::Push);
    }

    pub fn pop(&mut self) {
        assert!(self.stack.len() > 1, "矩阵栈下溢");
        self.stack.pop();
        self.trace.push(Op::Pop);
    }

    pub fn translate(&mut self, x: f32, y: f32, z: f32) {
        let top = *self.current();
        let m = mul(&top, &translation(x, y, z));
        *self.stack.last_mut().unwrap() = m;
        self.trace.push(Op::Translate([x, y, z]));
    }

    pub fn rotate(&mut self, angle_deg: f32, x: f32, y: f32, z: f32) {
        let top = *self.current();
        let m = mul(&top, &rotation(angle_deg, x, y, z));
        *self.stack.last_mut().unwrap() = m;
        self.trace.push(Op::Rotate([angle_deg, x, y, z]));
    }

    pub fn scale(&mut self, x: f32, y: f32, z: f32) {
        let top = *self.current();
        let m = mul(&top, &scaling(x, y, z));
        *self.stack.last_mut().unwrap() = m;
        self.trace.push(Op::Scale([x, y, z]));
    }

    pub fn color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.color = [r, g, b, a];
        self.trace.push(Op::Color([r, g, b, a]));
    }

    /// 当前颜色状态（源 `glColor4f` 的等价物；供烘焙取 tint）。
    pub fn current_color(&self) -> [f32; 4] {
        self.color
    }

    pub fn record_render_item(&mut self) {
        self.trace.push(Op::RenderItem);
    }

    pub fn record_draw(&mut self, id: &str) {
        self.trace.push(Op::Draw {
            id: id.to_string(),
            m: *self.current(),
        });
    }

    pub fn record_draw_slow(&mut self, id: &str) {
        self.trace.push(Op::DrawSlow {
            id: id.to_string(),
            m: *self.current(),
        });
    }
}
