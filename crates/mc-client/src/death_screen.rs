//! 死亡屏幕（源 `client/gui/screens/DeathScreen.cpp`）。
//!
//! 对应 PORT-CLIENT-015：按钮布局、`WAIT_TICKS=30` 的等待期、死亡文案（2× 缩放）
//! 与背景渐变、点击动作。

use crate::font::Font;
use crate::gui2d::GuiComponent;
use mc_render::tesselator::{Tesselator, Vertex};

/// 源 `static const int WAIT_TICKS = 30;`。
pub const WAIT_TICKS: i32 = 30;

/// 死亡屏幕上的按钮。
#[derive(Debug, Clone, PartialEq)]
pub struct DeathButton {
    pub id: i32,
    pub msg: &'static str,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// 源 `DeathScreen::buttonClicked` 的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathClick {
    Respawn,
    MainMenu,
    None,
}

/// 源 `DeathScreen` 的可测状态。
#[derive(Debug, Clone)]
pub struct DeathScreen {
    pub width: i32,
    pub height: i32,
    pub respawn: DeathButton,
    pub title: DeathButton,
    pub tick: i32,
    pub has_chosen: bool,
}

impl DeathScreen {
    /// 源 `init`（`DeathScreen.cpp:26-41`）+ 构造器默认。
    pub fn new(width: i32, height: i32, touchscreen: bool) -> Self {
        let (w, h) = if touchscreen { (66, 26) } else { (200, 24) };
        DeathScreen {
            width,
            height,
            respawn: DeathButton {
                id: 1,
                msg: "Respawn!",
                x: 0,
                y: 0,
                width: w,
                height: h,
            },
            title: DeathButton {
                id: 2,
                msg: "Main menu",
                x: 0,
                y: 0,
                width: w,
                height: h,
            },
            tick: 0,
            has_chosen: false,
        }
    }

    /// 源 `setupPositions`（`DeathScreen.cpp:43-52`）。
    pub fn setup_positions(&mut self) {
        self.respawn.width = self.width / 4;
        self.title.width = self.width / 4;
        self.respawn.y = self.height / 2;
        self.title.y = self.height / 2;
        self.respawn.x = self.width / 2 - self.respawn.width - 10;
        self.title.x = self.width / 2 + 10;
    }

    /// 源 `tick`：`++_tick`。
    pub fn tick(&mut self) {
        self.tick += 1;
    }

    /// 源 `render` 的背景渐变（`0x60500000` → `0xa0803030`）。
    pub fn render_background(&self, t: &mut Tesselator) -> Vec<Vertex> {
        let g = GuiComponent::new();
        g.fill_gradient_int(
            0,
            0,
            self.width,
            self.height,
            0x6050_0000u32 as i32,
            0xa080_3030u32 as i32,
            t,
        )
    }

    /// 源 `render` 的死亡文案：先 `glScalef(2,2,2)`，再居中于 `(width/2/2, height/8)`。
    pub fn title_text(&self, font: &Font, t: &mut Tesselator) -> Vec<Vertex> {
        let g = GuiComponent::new();
        let cx = self.width / 2 / 2;
        let cy = self.height / 8;
        g.draw_centered_string(font, t, "You died!", cx, cy, 0x00ff_ffff)
    }

    /// 源 `render` 的 `_tick >= WAIT_TICKS` 判定（决定是否绘制按钮）。
    pub fn buttons_visible(&self) -> bool {
        self.tick >= WAIT_TICKS
    }

    /// 源 `buttonClicked`（`DeathScreen.cpp:70-84`）：前 30 tick 内点击无效。
    pub fn button_clicked(&mut self, id: i32) -> DeathClick {
        if self.tick < WAIT_TICKS {
            return DeathClick::None;
        }
        if id == self.respawn.id {
            self.has_chosen = true;
            DeathClick::Respawn
        } else if id == self.title.id {
            self.has_chosen = true;
            DeathClick::MainMenu
        } else {
            DeathClick::None
        }
    }
}
