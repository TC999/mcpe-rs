//! 纹理混合（源 client/renderer/Textures.cpp 的 smoothBlend/crispBlend）。
//! 对应 PORT-CLIENT-111：平滑混合的掩码技巧、清晰混合的 alpha 加权。

/// 源 smoothBlend：平均 alpha（左移 24）+ 掩码 0x00fefefe 后平均 RGB。
///
/// 掩码 0xfefefe 把每通道最低位清零，使两数相加不会产生跨通道进位。
pub fn smooth_blend(c0: i32, c1: i32) -> i32 {
    let a0 = ((c0 & 0xff00_0000u32 as i32) >> 24) & 0xff;
    let a1 = ((c1 & 0xff00_0000u32 as i32) >> 24) & 0xff;
    ((a0 + a1) >> 1) << 24 | (((c0 & 0x00fe_fefeu32 as i32) + (c1 & 0x00fe_fefeu32 as i32)) >> 1)
}

/// 源 crispBlend：按 alpha 加权平均 RGB；两 alpha 皆为 0 时退化为 alpha=0 的直接平均。
pub fn crisp_blend(c0: i32, c1: i32) -> i32 {
    let mut a0 = ((c0 & 0xff00_0000u32 as i32) >> 24) & 0xff;
    let mut a1 = ((c1 & 0xff00_0000u32 as i32) >> 24) & 0xff;

    let mut a = 255;
    if a0 + a1 == 0 {
        a0 = 1;
        a1 = 1;
        a = 0;
    }

    let r0 = ((c0 >> 16) & 0xff) * a0;
    let g0 = ((c0 >> 8) & 0xff) * a0;
    let b0 = (c0 & 0xff) * a0;

    let r1 = ((c1 >> 16) & 0xff) * a1;
    let g1 = ((c1 >> 8) & 0xff) * a1;
    let b1 = (c1 & 0xff) * a1;

    let r = (r0 + r1) / (a0 + a1);
    let g = (g0 + g1) / (a0 + a1);
    let b = (b0 + b1) / (a0 + a1);

    (a << 24) | (r << 16) | (g << 8) | b
}

/// 源 Textures::tick 里的动态纹理在图集中的子块坐标。
pub fn dynamic_tex_offset(tex_index: i32, sub_x: i32, sub_y: i32) -> (i32, i32) {
    (
        tex_index % 16 * 16 + sub_x * 16,
        tex_index / 16 * 16 + sub_y * 16,
    )
}
