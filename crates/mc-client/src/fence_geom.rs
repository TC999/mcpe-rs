//! 栅栏顶点分段（源 client/renderer/TileRenderer.cpp 的 tesselateFenceInWorld）。
//! 对应 PORT-CLIENT-094：主柱 + 两组横杆的 setShape 参数。

/// 一次 setShape 的 6 个参数。
pub type Shape6 = (f32, f32, f32, f32, f32, f32);

/// 栅栏的全部形状段（按源顺序）。
#[derive(Debug, Clone, PartialEq)]
pub struct FenceSegments {
    pub pillar: Shape6,
    pub bars: Vec<Shape6>,
}

/// 源 tesselateFenceInWorld 的形状序列。
pub fn fence_segments(l: bool, r: bool, u: bool, d: bool) -> FenceSegments {
    let a0 = 6.0 / 16.0;
    let b0 = 10.0 / 16.0;
    let pillar = (a0, 0.0, a0, b0, 1.0, b0);

    let mut vertical = l || r;
    let horizontal = u || d;
    if !vertical && !horizontal {
        vertical = true;
    }

    let a = 7.0 / 16.0;
    let b = 9.0 / 16.0;

    let x0 = if l { 0.0 } else { a };
    let x1 = if r { 1.0 } else { b };
    let z0 = if u { 0.0 } else { a };
    let z1 = if d { 1.0 } else { b };

    let mut bars = Vec::new();
    for &(h0, h1) in &[(12.0 / 16.0, 15.0 / 16.0), (6.0 / 16.0, 9.0 / 16.0)] {
        if vertical {
            bars.push((x0, h0, a, x1, h1, b));
        }
        if horizontal {
            bars.push((a, h0, z0, b, h1, z1));
        }
    }

    FenceSegments { pillar, bars }
}
