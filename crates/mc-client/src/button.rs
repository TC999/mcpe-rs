//! 按钮组件（源 `client/gui/components/Button.cpp` 的桌面态路径）。
//!
//! 对应 PORT-CLIENT-004：`GuiElement` 字段、`Button` 命中测试/状态机、
//! `renderBg`（两次 blit）与 `renderFace`（居中文字）。Touch 变体另行成卡。

use crate::font::Font;
use crate::gui2d::GuiComponent;
use mc_render::tesselator::{Tesselator, Vertex};

/// 源 `GuiElement`（`GuiElement.h:8-25`）。
#[derive(Debug, Clone, Copy)]
pub struct GuiElement {
    pub active: bool,
    pub visible: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl GuiElement {
    pub fn new(active: bool, visible: bool, x: i32, y: i32, width: i32, height: i32) -> Self {
        GuiElement {
            active,
            visible,
            x,
            y,
            width,
            height,
        }
    }

    /// 源 `GuiElement::pointInside`（`GuiElement.cpp`）。
    pub fn point_inside(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }
}

/// 源 `Button`（`Button.h:13-40`）。
#[derive(Debug, Clone)]
pub struct Button {
    pub elem: GuiElement,
    pub id: i32,
    pub msg: String,
    pub selected: bool,
    pub currently_down: bool,
}

impl Button {
    pub fn new(id: i32, x: i32, y: i32, width: i32, height: i32, msg: &str) -> Self {
        Button {
            elem: GuiElement::new(true, true, x, y, width, height),
            id,
            msg: msg.to_string(),
            selected: false,
            currently_down: false,
        }
    }

    /// 源 `Button::clicked`（`Button.cpp`）：`active && 命中`。
    pub fn clicked(&self, mx: i32, my: i32) -> bool {
        self.elem.active && self.is_inside(mx, my)
    }

    /// 源 `Button::isInside`。
    pub fn is_inside(&self, xm: i32, ym: i32) -> bool {
        xm >= self.elem.x
            && ym >= self.elem.y
            && xm < self.elem.x + self.elem.width
            && ym < self.elem.y + self.elem.height
    }

    /// 源 `Button::hovered`：仅在触摸屏下、按下且命中时为真。
    pub fn hovered(&self, touchscreen: bool, xm: i32, ym: i32) -> bool {
        if touchscreen {
            self.currently_down && self.is_inside(xm, ym)
        } else {
            false
        }
    }

    /// 源 `Button::getYImage`：inactive→0，hovered→2，否则 1。
    pub fn get_y_image(&self, hovered: bool) -> i32 {
        let mut res = 1;
        if !self.elem.active {
            res = 0;
        } else if hovered {
            res = 2;
        }
        res
    }

    pub fn set_pressed(&mut self) {
        self.currently_down = true;
    }

    pub fn released(&mut self) {
        self.currently_down = false;
    }

    /// 源 `Button::renderBg`：两次 `blit`（`gui/gui.png` 按钮皮肤）。
    pub fn render_bg(
        &self,
        t: &mut Tesselator,
        touchscreen: bool,
        xm: i32,
        ym: i32,
    ) -> Vec<Vertex> {
        let g = GuiComponent::new();
        let y_image = self.get_y_image(self.selected || self.hovered(touchscreen, xm, ym));
        let mut out = g.blit_int(
            self.elem.x,
            self.elem.y,
            0,
            46 + y_image * 20,
            self.elem.width / 2,
            self.elem.height,
            0,
            20,
            t,
        );
        let right = g.blit_int(
            self.elem.x + self.elem.width / 2,
            self.elem.y,
            200 - self.elem.width / 2,
            46 + y_image * 20,
            self.elem.width / 2,
            self.elem.height,
            0,
            20,
            t,
        );
        out.extend(right);
        out
    }

    /// 源 `Button::renderFace`：按 active / hover / selected 选色居中绘制文字。
    #[allow(clippy::too_many_arguments)]
    pub fn render_face(
        &self,
        font: &Font,
        t: &mut Tesselator,
        touchscreen: bool,
        xm: i32,
        ym: i32,
    ) -> Vec<Vertex> {
        let g = GuiComponent::new();
        let cx = self.elem.x + self.elem.width / 2;
        let cy = self.elem.y + (self.elem.height - 8) / 2;
        let color = if !self.elem.active {
            0xffa0_a0a0u32 as i32
        } else if self.hovered(touchscreen, xm, ym) || self.selected {
            0x00ff_ffa0u32 as i32
        } else {
            0x00e0_e0e0u32 as i32
        };
        g.draw_centered_string(font, t, &self.msg, cx, cy, color)
    }

    /// 源 `Button::render`：先背景，再文字。
    pub fn render(
        &self,
        font: &Font,
        t: &mut Tesselator,
        touchscreen: bool,
        xm: i32,
        ym: i32,
    ) -> Vec<Vertex> {
        let mut out = self.render_bg(t, touchscreen, xm, ym);
        out.extend(self.render_face(font, t, touchscreen, xm, ym));
        out
    }
}

/// 源 `BlankButton`：不可见按钮，仅用于点击区域。
pub fn blank_button(id: i32, x: i32, y: i32, width: i32, height: i32) -> Button {
    let mut b = Button::new(id, x, y, width, height, "");
    b.elem.visible = false;
    b
}
