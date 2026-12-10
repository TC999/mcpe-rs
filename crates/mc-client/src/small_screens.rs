//! 小型屏幕组：`InBedScreen` / `ProgressScreen` / `ChatScreen`。
//!
//! 对应 PORT-CLIENT-017。三者的加载/进度/聊天交互都以输入替代 `Minecraft` 状态。

use crate::font::Font;
use crate::hud::{add_message, GuiState};
use crate::screen::Screen;
use mc_render::tesselator::{Tesselator, Vertex};

/// `InBedScreen` 的按钮。
#[derive(Debug, Clone, PartialEq)]
pub struct InBedButton {
    pub id: i32,
    pub msg: &'static str,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// `InBedScreen` 的点击动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InBedClick {
    LeaveBed,
    None,
}

/// 源 `InBedScreen` 的可测状态。
#[derive(Debug, Clone)]
pub struct InBedScreen {
    pub width: i32,
    pub height: i32,
    pub wake: InBedButton,
}

impl InBedScreen {
    pub fn new(width: i32, height: i32, touchscreen: bool) -> Self {
        let (w, h) = if touchscreen { (66, 26) } else { (200, 24) };
        InBedScreen {
            width,
            height,
            wake: InBedButton {
                id: 1,
                msg: "Leave Bed",
                x: 0,
                y: 0,
                width: w,
                height: h,
            },
        }
    }

    /// 源 `InBedScreen::setupPositions`（`InBedScreen.cpp:34-39`）。
    pub fn setup_positions(&mut self) {
        self.wake.width = self.width / 2;
        self.wake.height = (self.height as f32 * 0.2) as i32;
        self.wake.y = self.height - (self.wake.height as f32 * 1.5) as i32;
        self.wake.x = self.width / 2 - self.wake.width / 2;
    }

    /// 源 `buttonClicked`：唤醒并关屏。
    pub fn button_clicked(&self, id: i32) -> InBedClick {
        if id == self.wake.id {
            InBedClick::LeaveBed
        } else {
            InBedClick::None
        }
    }
}

/// `ProgressScreen::tick` 的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgressTick {
    None,
    /// 10 秒仍未连上 → `DisconnectionScreen("Could not connect to server. Try again.")`。
    Disconnect,
}

/// 源 `ProgressScreen::render` 的输出。
#[derive(Debug, Clone)]
pub struct ProgressFrame {
    pub steps: Vec<&'static str>,
    pub dirt: Vec<Vertex>,
    pub bar: Vec<Vertex>,
    pub title_x: i32,
    pub title_y: i32,
    pub status_x: i32,
    pub status_y: i32,
    pub spinner: Option<(usize, i32, i32)>,
}

/// 源 `ProgressScreen` 的可测状态。
#[derive(Debug, Clone)]
pub struct ProgressScreen {
    pub width: i32,
    pub height: i32,
    pub ticks: i32,
}

impl ProgressScreen {
    pub fn new(width: i32, height: i32) -> Self {
        ProgressScreen {
            width,
            height,
            ticks: 0,
        }
    }

    /// 源 `tick`（`ProgressScreen.cpp` 末尾）：200 tick 且 `statusId == 0` → 断线屏。
    pub fn tick(&mut self, status_id: i32) -> ProgressTick {
        self.ticks += 1;
        if self.ticks == 10 * mc_core::consts::TICKS_PER_SECOND && status_id == 0 {
            ProgressTick::Disconnect
        } else {
            ProgressTick::None
        }
    }

    /// 源 `render`（`ProgressScreen.cpp:17-101`）的几何与文字位置。
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        t: &mut Tesselator,
        font: &Font,
        level_generated: bool,
        percentage: i32,
        status_id: i32,
        status: &str,
        time_s: f32,
    ) -> Option<ProgressFrame> {
        if level_generated {
            return None;
        }
        let mut steps: Vec<&'static str> = vec!["background"];

        // 泥土平铺（`gui/background.png`，32 像素）
        let s = 32.0f32;
        let w = self.width as f32;
        let h = self.height as f32;
        t.begin_quads();
        t.color_rgb_packed(0x40_40_40);
        t.vertex_uv(0.0, h, 0.0, 0.0, h / s);
        t.vertex_uv(w, h, 0.0, w / s, h / s);
        t.vertex_uv(w, 0.0, 0.0, w / s, 0.0);
        t.vertex_uv(0.0, 0.0, 0.0, 0.0, 0.0);
        let dirt = t.end();

        let mut bar = Vec::new();
        if percentage >= 0 {
            steps.push("progress_bar");
            let bw = 100;
            let bh = 2;
            let x = self.width / 2 - bw / 2;
            let y = self.height / 2 + 16;
            t.begin_quads();
            t.color_rgb_packed(0x80_8080);
            t.vertex(x as f32, y as f32, 0.0);
            t.vertex(x as f32, (y + bh) as f32, 0.0);
            t.vertex((x + bw) as f32, (y + bh) as f32, 0.0);
            t.vertex((x + bw) as f32, y as f32, 0.0);
            t.color_rgb_packed(0x0080_ff80);
            t.vertex(x as f32, y as f32, 0.0);
            t.vertex(x as f32, (y + bh) as f32, 0.0);
            t.vertex((x + percentage) as f32, (y + bh) as f32, 0.0);
            t.vertex((x + percentage) as f32, y as f32, 0.0);
            bar = t.end();
        }

        steps.push("title");
        let title = "Generating world";
        let title_x = (self.width - font.width(title)) / 2;
        let title_y = self.height / 2 - 4 - 16;

        steps.push("status");
        let status_width = font.width(status);
        let status_x = (self.width - status_width) / 2;
        let status_y = self.height / 2 - 4 + 8;

        let mut spinner = None;
        if status_id == 0 {
            steps.push("spinner");
            let spinner_x = status_x + status_width + 6;
            let n = ((5.5f32 * time_s) as i32) % 4;
            spinner = Some((n as usize, spinner_x, status_y));
        }

        Some(ProgressFrame {
            steps,
            dirt,
            bar,
            title_x,
            title_y,
            status_x,
            status_y,
            spinner,
        })
    }
}

/// 源 `ChatScreen::render` 的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatOutcome {
    /// `status <= -1`：什么都不做。
    Idle,
    /// 关屏（可能同时加了一条消息）。
    Close,
}

/// 源 `ChatScreen::render`（`ChatScreen.cpp:12-25`）。
/// `input` 为对话框返回的文本行（`getUserInput()`）。
pub fn chat_render(
    status: i32,
    input: Option<&[String]>,
    gui: &mut GuiState,
    font: &Font,
) -> (ChatOutcome, Option<String>) {
    if status <= -1 {
        return (ChatOutcome::Idle, None);
    }
    let mut added = None;
    if status == 1 {
        if let Some(lines) = input {
            if let Some(first) = lines.first() {
                if !first.is_empty() {
                    add_message(gui, font, first.clone());
                    added = Some(first.clone());
                }
            }
        }
    }
    (ChatOutcome::Close, added)
}

/// 供 `ProgressScreen` 复用：`Screen::renderBackground` 的输入（关卡已生成判定）。
pub fn progress_uses_screen_background(screen: &Screen) -> bool {
    screen.level_generated
}
