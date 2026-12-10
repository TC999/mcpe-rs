//! 雾色与天空色混合（源 client/renderer/GameRenderer.cpp 的 getFogColor 使用段）。
//! 对应 PORT-CLIENT-099：whiteness 混合、液体覆盖、亮度调制、anaglyph 重算。

/// 液体状态（决定雾色覆盖）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiquidKind {
    None,
    Water,
    Lava,
}

/// 源雾色计算。参数对应源码的多个输入，保留扁平签名以便逐项对拍。
#[allow(clippy::too_many_arguments)]
pub fn fog_color(
    fog: (f32, f32, f32),
    sky: (f32, f32, f32),
    whiteness: f32,
    liquid: LiquidKind,
    fog_br_o: f32,
    fog_br: f32,
    a: f32,
    anaglyph3d: bool,
) -> (f32, f32, f32) {
    let mut fr = fog.0 + (sky.0 - fog.0) * whiteness;
    let mut fg = fog.1 + (sky.1 - fog.1) * whiteness;
    let mut fb = fog.2 + (sky.2 - fog.2) * whiteness;

    if liquid == LiquidKind::Water {
        fr = 0.02;
        fg = 0.02;
        fb = 0.2;
    } else if liquid == LiquidKind::Lava {
        fr = 0.6;
        fg = 0.1;
        fb = 0.0;
    }

    let brr = fog_br_o + (fog_br - fog_br_o) * a;
    fr *= brr;
    fg *= brr;
    fb *= brr;

    if anaglyph3d {
        let frr = (fr * 30.0 + fg * 59.0 + fb * 11.0) / 100.0;
        let fgg = (fr * 30.0 + fg * 70.0) / 100.0;
        let fbb = (fr * 30.0 + fb * 70.0) / 100.0;
        fr = frr;
        fg = fgg;
        fb = fbb;
    }

    (fr, fg, fb)
}
