//! 方块面 UV 与顶点（源 client/renderer/TileRenderer.cpp 的 renderFaceDown/renderFaceUp 等）。
//! 对应 PORT-CLIENT-091：纹理 UV 按形状偏移、越界回退、顶点 = 坐标 + 偏移。

/// 面 UV 结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceUv {
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
}

/// 源各 renderFace* 的 UV 计算（以 Down 为例，xx/zz 用水平两轴）。
pub fn face_uv(tex: i32, x0: f32, x1: f32, z0: f32, z1: f32) -> FaceUv {
    let xt = (tex & 0xf) << 4;
    let yt = tex & 0xf0;

    let mut u0 = (xt as f32 + x0 * 16.0) / 256.0;
    let mut u1 = (xt as f32 + x1 * 16.0 - 0.01) / 256.0;
    let mut v0 = (yt as f32 + z0 * 16.0) / 256.0;
    let mut v1 = (yt as f32 + z1 * 16.0 - 0.01) / 256.0;

    if x0 < 0.0 || x1 > 1.0 {
        u0 = (xt as f32 + 0.0 * 15.99) / 256.0;
        u1 = (xt as f32 + 1.0 * 15.99) / 256.0;
    }
    if z0 < 0.0 || z1 > 1.0 {
        v0 = (yt as f32 + 0.0 * 15.99) / 256.0;
        v1 = (yt as f32 + 1.0 * 15.99) / 256.0;
    }

    FaceUv { u0, u1, v0, v1 }
}

/// 源顶点：x0 = x + xx0、x1 = x + xx1；y0 = y + yy0；z0/z1 同理。
pub fn face_verts(
    x: f32,
    y: f32,
    z: f32,
    shape: (f32, f32, f32, f32, f32, f32),
) -> (f32, f32, f32, f32, f32, f32) {
    let (xx0, yy0, zz0, xx1, _yy1, zz1) = shape;
    (x + xx0, y + yy0, z + zz0, x + xx1, y + yy0, z + zz1)
}

/// 作物行的 y 偏移（源 tesselateRowInWorld：y - 1/16）。
pub fn row_y(y: f32) -> f32 {
    y - 1.0 / 16.0
}
