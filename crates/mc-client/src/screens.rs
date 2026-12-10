//! 屏幕工厂（源 `client/gui/screens/ScreenChooser.cpp` + `ScreenId` 枚举）。
//!
//! 对应 PORT-CLIENT-012：按 `ScreenId` 与触摸屏开关构造具体屏幕，并接到 PORT-CLIENT-009
//! 的 `AppState::set_screen`。具体 Screen 的内容（按钮布局/渲染）另行成卡。

use crate::app::{AppState, ScreenFlags, SetScreenOutcome};

/// 源 `ScreenId`（`ScreenChooser.h:4-12`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenId {
    None,
    StartMenu,
    JoinGame,
    Pause,
    PausePrev,
    SelectWorld,
    BlockSelection,
}

/// 具体屏幕种类（源中由 `new Touch::Xxx / new Xxx` 决定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenKind {
    StartMenu,
    TouchStartMenu,
    SelectWorld,
    TouchSelectWorld,
    JoinGame,
    TouchJoinGame,
    /// 源 `new PauseScreen(bool)`。
    Pause(bool),
    BlockSelection,
    TouchBlockSelection,
}

impl ScreenKind {
    /// 各屏幕的框架标志（据各 `Screen` 子类的重写，`Screen.cpp` 默认值 true/false）。
    pub fn flags(self) -> ScreenFlags {
        match self {
            ScreenKind::StartMenu | ScreenKind::TouchStartMenu => ScreenFlags {
                is_error: false,
                is_in_game: false,
                render_game_behind: true,
                pass_events: false,
            },
            ScreenKind::JoinGame | ScreenKind::TouchJoinGame => ScreenFlags {
                is_error: false,
                is_in_game: false,
                render_game_behind: true,
                pass_events: false,
            },
            // SelectWorldScreen::isInGameScreen() 返回 true（!）
            ScreenKind::SelectWorld | ScreenKind::TouchSelectWorld => ScreenFlags {
                is_error: false,
                is_in_game: true,
                render_game_behind: true,
                pass_events: false,
            },
            ScreenKind::Pause(_) | ScreenKind::BlockSelection | ScreenKind::TouchBlockSelection => {
                ScreenFlags {
                    is_error: false,
                    is_in_game: true,
                    render_game_behind: true,
                    pass_events: false,
                }
            }
        }
    }

    /// 稳定的种类名（对拍用）。
    pub fn name(self) -> &'static str {
        match self {
            ScreenKind::StartMenu => "StartMenu",
            ScreenKind::TouchStartMenu => "TouchStartMenu",
            ScreenKind::SelectWorld => "SelectWorld",
            ScreenKind::TouchSelectWorld => "TouchSelectWorld",
            ScreenKind::JoinGame => "JoinGame",
            ScreenKind::TouchJoinGame => "TouchJoinGame",
            ScreenKind::Pause(false) => "Pause(false)",
            ScreenKind::Pause(true) => "Pause(true)",
            ScreenKind::BlockSelection => "BlockSelection",
            ScreenKind::TouchBlockSelection => "TouchBlockSelection",
        }
    }
}

/// 源 `ScreenChooser::createScreen`（`ScreenChooser.cpp:16-61`）。
pub fn create_screen(id: ScreenId, touchscreen: bool) -> Option<ScreenKind> {
    if touchscreen {
        match id {
            ScreenId::StartMenu => Some(ScreenKind::TouchStartMenu),
            ScreenId::SelectWorld => Some(ScreenKind::TouchSelectWorld),
            ScreenId::JoinGame => Some(ScreenKind::TouchJoinGame),
            ScreenId::Pause => Some(ScreenKind::Pause(false)),
            ScreenId::PausePrev => Some(ScreenKind::Pause(true)),
            ScreenId::BlockSelection => Some(ScreenKind::TouchBlockSelection),
            ScreenId::None => None,
        }
    } else {
        match id {
            ScreenId::StartMenu => Some(ScreenKind::StartMenu),
            ScreenId::SelectWorld => Some(ScreenKind::SelectWorld),
            ScreenId::JoinGame => Some(ScreenKind::JoinGame),
            ScreenId::Pause => Some(ScreenKind::Pause(false)),
            ScreenId::PausePrev => Some(ScreenKind::Pause(true)),
            ScreenId::BlockSelection => Some(ScreenKind::BlockSelection),
            ScreenId::None => None,
        }
    }
}

/// 源 `ScreenChooser::setScreen`（`ScreenChooser.cpp:63-68`）：构造后交给 `Minecraft::setScreen`。
pub fn chooser_set_screen(
    state: &mut AppState,
    id: ScreenId,
    touchscreen: bool,
) -> (Option<ScreenKind>, SetScreenOutcome) {
    let kind = create_screen(id, touchscreen);
    let outcome = match kind {
        Some(k) => state.set_screen(Some(k.flags())),
        None => state.set_screen(None),
    };
    (kind, outcome)
}
