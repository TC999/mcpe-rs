//! 暂停菜单（源 `client/gui/screens/PauseScreen.cpp`）。
//!
//! 对应 PORT-CLIENT-014：按钮集合的构造（触摸/非触摸、单机/服务器）、
//! `setupPositions` 布局、点击动作与「服务器可见性」文案。

/// 源 `OptionButton::ButtonId`。
pub const OPTION_BUTTON_ID: i32 = 9_999_999;

/// 源 `Button`/`Touch::TButton`/`OptionButton` 的最小视图。
#[derive(Debug, Clone, PartialEq)]
pub struct PauseButton {
    pub id: i32,
    pub msg: String,
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
    pub is_option: bool,
}

/// 源 `PauseScreen::buttonClicked` 的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseClick {
    CloseScreen,
    LeaveGame,
    LeaveGameSaveLocal,
    ToggleServerVisibility,
    ToggleOption,
    None,
}

/// 源 `PauseScreen` 的可测状态。
#[derive(Debug, Clone)]
pub struct PauseMenu {
    pub width: i32,
    pub height: i32,
    pub was_back_paused: bool,
    pub save_step: i32,
    pub visible_time: i32,
    pub buttons: Vec<PauseButton>,
    /// 下标指向 `buttons`（源 `tabButtons`，排除 OptionButton）。
    pub tab_indices: Vec<usize>,
}

/// 源 `PauseScreen::init`（`PauseScreen.cpp:66-131`）。
pub fn init(
    width: i32,
    height: i32,
    was_back_paused: bool,
    touchscreen: bool,
    has_raknet: bool,
    is_server: bool,
) -> PauseMenu {
    let (bw, bh) = if touchscreen { (66, 26) } else { (200, 24) };
    let mut buttons = Vec::new();
    buttons.push(PauseButton {
        id: 1,
        msg: "Back to game".to_string(),
        width: bw,
        height: bh,
        x: 0,
        y: 0,
        is_option: false,
    });
    buttons.push(PauseButton {
        id: 2,
        msg: "Quit to title".to_string(),
        width: bw,
        height: bh,
        x: 0,
        y: 0,
        is_option: false,
    });
    // bSound / bThirdPerson / bHideGui：ImageDef 26x20（39*0.666667, 31*0.666667 截断）
    for _ in 0..3 {
        buttons.push(PauseButton {
            id: OPTION_BUTTON_ID,
            msg: String::new(),
            width: 26,
            height: 20,
            x: 0,
            y: 0,
            is_option: true,
        });
    }

    if has_raknet {
        if is_server {
            buttons.push(PauseButton {
                id: 4,
                msg: String::new(),
                width: bw,
                height: bh,
                x: 0,
                y: 0,
                is_option: false,
            });
        } else {
            buttons.push(PauseButton {
                id: 3,
                msg: "Quit and copy map".to_string(),
                width: bw,
                height: bh,
                x: 0,
                y: 0,
                is_option: false,
            });
        }
    }

    let tab_indices: Vec<usize> = buttons
        .iter()
        .enumerate()
        .filter(|(_, b)| !b.is_option)
        .map(|(i, _)| i)
        .collect();

    let mut menu = PauseMenu {
        width,
        height,
        was_back_paused,
        save_step: 0,
        visible_time: 0,
        buttons,
        tab_indices,
    };
    let _ = &mut menu;
    menu
}

impl PauseMenu {
    /// 源 `PauseScreen::setupPositions`（`PauseScreen.cpp:133-166`）。
    pub fn setup_positions(&mut self) {
        self.save_step = 0;
        let y_base = 16;

        // 宽 160 的四个按钮（按 id 定位）
        for b in self.buttons.iter_mut() {
            if !b.is_option {
                b.width = 160;
            }
        }

        for b in self.buttons.iter_mut() {
            match b.id {
                1 => {
                    b.x = (self.width - b.width) / 2;
                    b.y = y_base + 32;
                }
                2 => {
                    b.x = (self.width - b.width) / 2;
                    b.y = y_base + 64;
                }
                3 | 4 => {
                    b.x = (self.width - b.width) / 2;
                    b.y = y_base + 96;
                }
                _ => {}
            }
        }

        // 三个 OptionButton：y=8，x 从 4 开始，间距 4
        let mut x = 4;
        for b in self.buttons.iter_mut() {
            if b.is_option {
                b.y = 8;
                b.x = x;
                x = b.x + 4 + b.width;
            }
        }
    }

    /// 源 `PauseScreen::tick`：`super::tick()` 后 `visibleTime++`。
    pub fn tick(&mut self) {
        self.visible_time += 1;
    }

    /// 源 `PauseScreen::buttonClicked`（`PauseScreen.cpp:186-215`）。
    pub fn button_clicked(&self, id: i32) -> PauseClick {
        match id {
            1 => PauseClick::CloseScreen,
            2 => PauseClick::LeaveGame,
            3 => PauseClick::LeaveGameSaveLocal,
            4 => PauseClick::ToggleServerVisibility,
            OPTION_BUTTON_ID => PauseClick::ToggleOption,
            _ => PauseClick::None,
        }
    }
}

/// 源 `PauseScreen::updateServerVisibilityText`（`PauseScreen.cpp:217-226`）。
pub fn server_visibility_text(allows_incoming: bool) -> &'static str {
    if allows_incoming {
        "Server is visible"
    } else {
        "Server is invisible"
    }
}

/// 源 `render` 的标题文字（居中于 width/2, 24，颜色 0xffffff）。
pub fn title_text(width: i32) -> (&'static str, i32, i32) {
    ("Game menu", width / 2, 24)
}
