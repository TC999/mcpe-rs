//! 环境光遮蔽四角颜色（源 client/renderer/TileRenderer.cpp 的 blsmooth 分支）。
//! 对应 PORT-CLIENT-092：4 角亮度平均、tint×面系数着色。

/// 源 4 角平均亮度：ll = (a + b + c + d) / 4。
pub fn avg4(a: f32, b: f32, c: f32, d: f32) -> f32 {
    (a + b + c + d) / 4.0
}

/// 非平滑分支：四角同为 ll0y0。
pub fn flat_ll(ll0y0: f32) -> [f32; 4] {
    [ll0y0; 4]
}

/// 四角颜色（rgb 三通道各 4 个）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AoColors {
    pub r: [f32; 4],
    pub g: [f32; 4],
    pub b: [f32; 4],
}

/// 源着色：base = tint（红/绿/蓝）或 1.0；cN = base * faceFactor * llN。
pub fn ao_colors(tint: Option<(f32, f32, f32)>, face_factor: f32, ll: [f32; 4]) -> AoColors {
    let (br, bg, bb) = tint.unwrap_or((1.0, 1.0, 1.0));
    let mut out = AoColors {
        r: [0.0; 4],
        g: [0.0; 4],
        b: [0.0; 4],
    };
    for (slot, &v) in out.r.iter_mut().zip(ll.iter()) {
        *slot = br * face_factor * v;
    }
    for (slot, &v) in out.g.iter_mut().zip(ll.iter()) {
        *slot = bg * face_factor * v;
    }
    for (slot, &v) in out.b.iter_mut().zip(ll.iter()) {
        *slot = bb * face_factor * v;
    }
    out
}
