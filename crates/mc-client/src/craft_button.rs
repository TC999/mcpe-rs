//! 合成按钮悬停判定（源 craft/PaneCraftingScreen.cpp 的 CraftButton::renderBg）。
//! 对应 PORT-CLIENT-050：触摸屏坐标边界检查。

#[allow(clippy::too_many_arguments)]
pub fn craft_button_hovered(
    active: bool,
    touchscreen: bool,
    currently_down: bool,
    xm: f32,
    ym: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> bool {
    if !active {
        return false;
    }
    if touchscreen {
        currently_down && xm >= x && ym >= y && xm < x + w && ym < y + h
    } else {
        false
    }
}
