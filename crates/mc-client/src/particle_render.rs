//! 粒子四边形几何（源 client/particle/Particle.cpp:74-94 的顶点部分）。
//!
//! 源用静态 xOff/yOff/zOff（相机插值位置）把粒子从世界坐标搬到相机空间；
//! 这里把它收进 ParticleCamera，语义一一对应：
//!
//!   xa  = cos(yRot * PI/180)，za  = sin(yRot * PI/180)      （ParticleEngine.cpp:41-42）
//!   xa2 = -za * sin(xRot * PI/180)，za2 = xa * sin(xRot * PI/180)
//!   ya  = cos(xRot * PI/180)
//!
//! 注意 renderLit（ENTITY_PARTICLE_TEXTURE）用 DEGRAD 常量，数值上与 PI/180 相同。

use mc_core::mth;
use mc_render::tesselator::{Tesselator, Vertex};

/// 源 ParticleEngine::render 的相机基向量（ParticleEngine.cpp:41-46）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleCamera {
    /// 源 Particle::xOff / yOff / zOff。
    pub x_off: f32,
    pub y_off: f32,
    pub z_off: f32,
    /// cos(yRot)、sin(yRot)。
    pub xa: f32,
    pub za: f32,
    /// -za*sin(xRot)、xa*sin(xRot)。
    pub xa2: f32,
    pub za2: f32,
    /// cos(xRot)。
    pub ya: f32,
}

impl ParticleCamera {
    /// 源 ParticleEngine::render（ParticleEngine.cpp:41-50）：用玩家插值位置与朝向。
    pub fn new(x: f32, y: f32, z: f32, y_rot: f32, x_rot: f32) -> Self {
        let xa = mth::cos(y_rot * mth::PI / 180.0);
        let za = mth::sin(y_rot * mth::PI / 180.0);
        let sin_x = mth::sin(x_rot * mth::PI / 180.0);
        ParticleCamera {
            x_off: x,
            y_off: y,
            z_off: z,
            xa,
            za,
            xa2: -za * sin_x,
            za2: xa * sin_x,
            ya: mth::cos(x_rot * mth::PI / 180.0),
        }
    }
}

/// 源 Particle::render 的四个顶点（Particle.cpp:89-92）。
///
/// 顶点顺序：(x-xa*r-xa2*r, y-ya*r, z-za*r-za2*r) → ... 顺时针一圈。
/// 颜色取顶点色（源 t.color(r,g,b) → 打包为 ABGR 全不透明）。
#[allow(clippy::too_many_arguments)]
pub fn particle_quad(
    t: &mut Tesselator,
    cam: &ParticleCamera,
    a: f32,
    pos: (f32, f32, f32),
    prev: (f32, f32, f32),
    size: f32,
    color: (f32, f32, f32),
    uv: (f32, f32, f32, f32),
) -> Vec<Vertex> {
    let (x, y, z) = pos;
    let (xo, yo, zo) = prev;
    let (u0, v0, u1, v1) = uv;
    let r = 0.1 * size;

    let px = xo + (x - xo) * a - cam.x_off;
    let py = yo + (y - yo) * a - cam.y_off;
    let pz = zo + (z - zo) * a - cam.z_off;

    t.begin_quads();
    t.color_f32(color.0, color.1, color.2, 1.0);
    t.vertex_uv(
        px - cam.xa * r - cam.xa2 * r,
        py - cam.ya * r,
        pz - cam.za * r - cam.za2 * r,
        u1,
        v1,
    );
    t.vertex_uv(
        px - cam.xa * r + cam.xa2 * r,
        py + cam.ya * r,
        pz - cam.za * r + cam.za2 * r,
        u1,
        v0,
    );
    t.vertex_uv(
        px + cam.xa * r + cam.xa2 * r,
        py + cam.ya * r,
        pz + cam.za * r + cam.za2 * r,
        u0,
        v0,
    );
    t.vertex_uv(
        px + cam.xa * r - cam.xa2 * r,
        py - cam.ya * r,
        pz + cam.za * r - cam.za2 * r,
        u0,
        v1,
    );
    t.end()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_basis_matches_source_formulas() {
        // Mth::sin/cos 走 65536 项查表（源 Mth.cpp:17-23），必须显式初始化
        mc_core::mth::init_mth();
        let cam = ParticleCamera::new(1.0, 2.0, 3.0, 90.0, 0.0);
        // yRot=90 → xa=cos90=0, za=sin90=1；xRot=0 → ya=1, xa2=0, za2=0
        assert!((cam.xa - 0.0).abs() < 1e-6);
        assert!((cam.za - 1.0).abs() < 1e-6);
        assert!((cam.ya - 1.0).abs() < 1e-6);
        assert!((cam.xa2 - 0.0).abs() < 1e-6);
        assert!((cam.za2 - 0.0).abs() < 1e-6);
        assert_eq!(cam.x_off, 1.0);
    }
}
