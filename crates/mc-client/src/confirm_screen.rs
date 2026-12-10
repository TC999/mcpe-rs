//! 确认对话框与断线屏（源 `ConfirmScreen` / `DisconnectionScreen` / `DeleteWorldScreen`）。
//!
//! 对应 PORT-CLIENT-022：按钮布局、标题绘制坐标、取消回调与删除世界的结果分支。

use crate::font::Font;
use crate::gui2d::GuiComponent;
use mc_render::tesselator::{Tesselator, Vertex};

/// 确认屏上的按钮。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmButton {
    pub id: i32,
    pub msg: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// 源 `ConfirmScreen` 的可测状态。
#[derive(Debug, Clone)]
pub struct ConfirmScreen {
    pub width: i32,
    pub height: i32,
    pub title1: String,
    pub title2: String,
    pub id: i32,
    pub yes_button: ConfirmButton,
    pub no_button: ConfirmButton,
}

impl ConfirmScreen {
    /// 源构造器（默认 Ok/Cancel）。
    pub fn new(
        width: i32,
        height: i32,
        title1: &str,
        title2: &str,
        id: i32,
        touchscreen: bool,
    ) -> Self {
        Self::with_texts(
            width,
            height,
            title1,
            title2,
            "Ok",
            "Cancel",
            id,
            touchscreen,
        )
    }

    /// 源第二个构造器（自定义按钮文本）。
    #[allow(clippy::too_many_arguments)]
    pub fn with_texts(
        width: i32,
        height: i32,
        title1: &str,
        title2: &str,
        yes: &str,
        no: &str,
        id: i32,
        touchscreen: bool,
    ) -> Self {
        let (w, h) = if touchscreen { (66, 26) } else { (200, 24) };
        ConfirmScreen {
            width,
            height,
            title1: title1.to_string(),
            title2: title2.to_string(),
            id,
            yes_button: ConfirmButton {
                id: 0,
                msg: yes.to_string(),
                x: 0,
                y: 0,
                width: w,
                height: h,
            },
            no_button: ConfirmButton {
                id: 1,
                msg: no.to_string(),
                x: 0,
                y: 0,
                width: w,
                height: h,
            },
        }
    }

    /// 源 `setupPositions`：按钮宽 120 高 24，`y = height/6 + 72`，左右各偏 4。
    pub fn setup_positions(&mut self) {
        const BUTTON_WIDTH: i32 = 120;
        const BUTTON_HEIGHT: i32 = 24;
        self.yes_button.x = self.width / 2 - BUTTON_WIDTH - 4;
        self.yes_button.y = self.height / 6 + 72;
        self.no_button.x = self.width / 2 + 4;
        self.no_button.y = self.height / 6 + 72;
        self.yes_button.width = BUTTON_WIDTH;
        self.no_button.width = BUTTON_WIDTH;
        self.yes_button.height = BUTTON_HEIGHT;
        self.no_button.height = BUTTON_HEIGHT;
    }

    /// 源 `handleBackEvent`：返回键抬起时视为取消。
    pub fn handle_back_event(&self, is_down: bool) -> Option<bool> {
        if !is_down {
            Some(self.post_result(false))
        } else {
            None
        }
    }

    /// 源 `buttonClicked`：`postResult(button->id == 0)`，返回其结果。
    pub fn button_clicked(&self, id: i32) -> bool {
        self.post_result(id == 0)
    }

    /// 源 `postResult` 的基类语义：把 `isOk` 交给父屏（这里直接返回）。
    pub fn post_result(&self, is_ok: bool) -> bool {
        is_ok
    }

    /// 源 `render` 的两行居中标题：`(width/2, 50)` 与 `(width/2, 70)`。
    pub fn title_vertices(&self, font: &Font, t: &mut Tesselator) -> Vec<Vertex> {
        let g = GuiComponent::new();
        let mut out =
            g.draw_centered_string(font, t, &self.title1, self.width / 2, 50, 0x00ff_ffff);
        out.extend(g.draw_centered_string(font, t, &self.title2, self.width / 2, 70, 0x00ff_ffff));
        out
    }
}

/// 源 `DeleteWorldScreen` 的结果动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteResult {
    /// `isOk` → 删除存档并回到选择世界屏。
    DeleteAndBack,
    /// 取消 → 直接回到选择世界屏。
    Back,
}

/// 源 `DeleteWorldScreen` 的构造文本（`tabButtonIndex = 1`）。
pub fn delete_world_titles(world_name: &str) -> (String, String) {
    (
        "Are you sure you want to delete this world?".to_string(),
        format!("'{world_name}' will be lost forever!"),
    )
}

/// 源 `DeleteWorldScreen::postResult`：返回动作（删除与否都回到选择世界屏）。
pub fn delete_world_post_result(is_ok: bool) -> DeleteResult {
    if is_ok {
        DeleteResult::DeleteAndBack
    } else {
        DeleteResult::Back
    }
}

/// 源 `DisconnectionScreen` 的可测状态。
#[derive(Debug, Clone)]
pub struct DisconnectionScreen {
    pub width: i32,
    pub height: i32,
    pub msg: String,
    pub back: ConfirmButton,
}

impl DisconnectionScreen {
    /// 源构造 + `init`：按钮 id 1 "Ok"，宽 128，居中，`y = height/2`。
    pub fn new(width: i32, height: i32, msg: &str) -> Self {
        let mut s = DisconnectionScreen {
            width,
            height,
            msg: msg.to_string(),
            back: ConfirmButton {
                id: 1,
                msg: "Ok".to_string(),
                x: 0,
                y: 0,
                width: 128,
                height: 24,
            },
        };
        s.back.x = (s.width - s.back.width) / 2;
        s.back.y = s.height / 2;
        s
    }

    /// 源 `render` 的消息位置：`((width - 文本宽)/2, height/2 - 32)`（阴影绘制）。
    pub fn message_pos(&self, font: &Font) -> (i32, i32) {
        (
            (self.width - font.width(&self.msg)) / 2,
            self.height / 2 - 32,
        )
    }

    /// 源 `buttonClicked`：id == 1 → 退出游戏。
    pub fn button_clicked(&self, id: i32) -> bool {
        id == self.back.id
    }
}
