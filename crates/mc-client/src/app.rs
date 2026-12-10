//! 应用主循环与屏幕栈（源 `client/Minecraft.cpp` 的框架状态机）。
//!
//! 对应 PORT-CLIENT-009：`setScreen` 的调度/替换语义、`tickInput` 中屏幕分支对
//! 调度屏幕的消费，以及 `tick` 的步骤顺序（关卡生成前提前返回）。
//! `Screen` 对象被抽象为 `ScreenFlags`（渲染标志），副作用以返回值/轨迹表达。

/// 源 `Screen` 中框架需要的三个查询。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenFlags {
    pub is_error: bool,
    pub is_in_game: bool,
    pub render_game_behind: bool,
    /// 源 `Screen::passEvents`（默认 false）。
    pub pass_events: bool,
}

impl Default for ScreenFlags {
    fn default() -> Self {
        ScreenFlags {
            is_error: false,
            is_in_game: true,
            render_game_behind: true,
            pass_events: false,
        }
    }
}

/// 源 `SCREEN_STARTMENU` 的默认标志。
pub const START_MENU: ScreenFlags = ScreenFlags {
    is_error: false,
    is_in_game: false,
    render_game_behind: true,
    pass_events: false,
};

/// 源 `SCREEN_DEATH`。
pub const DEATH_SCREEN: ScreenFlags = ScreenFlags {
    is_error: false,
    is_in_game: true,
    render_game_behind: true,
    pass_events: false,
};

/// `setScreen` 的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetScreenOutcome {
    /// 处于屏幕事件回调中 → 延迟到 `tickInput` 末尾执行。
    Scheduled,
    /// 错误屏幕不允许被替换。
    Ignored,
    Replace {
        removed: bool,
        init_size: Option<(i32, i32)>,
        save_level: bool,
        grab_mouse: bool,
    },
}

/// 源 `Minecraft` 中与屏幕栈/主循环相关的状态。
#[derive(Debug, Clone)]
pub struct AppState {
    pub screen: Option<ScreenFlags>,
    pub screen_mutex: bool,
    pub has_scheduled_screen: bool,
    pub scheduled_screen: Option<ScreenFlags>,
    pub level_present: bool,
    pub player_present: bool,
    pub player_health: i32,
    pub pause: bool,
    pub is_generating_level: bool,
    pub signaled_generating_finished: bool,
    pub width: i32,
    pub height: i32,
    pub inv_gui_scale: f32,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            screen: None,
            screen_mutex: false,
            has_scheduled_screen: false,
            scheduled_screen: None,
            level_present: false,
            player_present: false,
            player_health: 20,
            pause: false,
            is_generating_level: false,
            signaled_generating_finished: true,
            width: 640,
            height: 480,
            inv_gui_scale: 1.0 / 3.0,
        }
    }
}

impl AppState {
    /// 源 `Minecraft::setScreen`（`Minecraft.cpp:1058-1093`）。
    pub fn set_screen(&mut self, target: Option<ScreenFlags>) -> SetScreenOutcome {
        if self.screen_mutex {
            self.has_scheduled_screen = true;
            self.scheduled_screen = target;
            return SetScreenOutcome::Scheduled;
        }

        if let Some(s) = target {
            if s.is_error {
                return SetScreenOutcome::Ignored;
            }
        }

        let target = if target.is_none() && !self.level_present {
            Some(START_MENU)
        } else {
            target
        };

        let removed = self.screen.is_some();
        self.screen = target;

        if let Some(s) = target {
            let init = Some((
                (self.width as f32 * self.inv_gui_scale) as i32,
                (self.height as f32 * self.inv_gui_scale) as i32,
            ));
            let save = s.is_in_game && self.level_present;
            SetScreenOutcome::Replace {
                removed,
                init_size: init,
                save_level: save,
                grab_mouse: false,
            }
        } else {
            SetScreenOutcome::Replace {
                removed,
                init_size: None,
                save_level: false,
                grab_mouse: true,
            }
        }
    }

    /// 源 `Minecraft::tickInput` 的屏幕分支（`Minecraft.cpp:617-628`）：
    /// 有屏幕且 `!passEvents` 时更新事件，并在末尾消费调度屏幕。
    pub fn tick_input_screen_branch(&mut self) -> Option<SetScreenOutcome> {
        let screen = self.screen?;
        if screen.is_error {
            // passEvents 与 is_error 无关；此处仅占位：真实来源是 screen->passEvents
        }
        self.screen_mutex = true;
        // screen->updateEvents() —— 事件处理在 Screen 层（PORT-CLIENT-008）
        self.screen_mutex = false;
        if self.has_scheduled_screen {
            let target = self.scheduled_screen;
            let out = self.set_screen(target);
            self.scheduled_screen = None;
            self.has_scheduled_screen = false;
            return Some(out);
        }
        None
    }

    /// 源 `Minecraft::tick`（`Minecraft.cpp:508-601`）的步骤顺序。
    pub fn tick_steps(&mut self, n_tick: i32, max_tick: i32) -> Vec<&'static str> {
        let mut steps = Vec::new();

        if self.screen.is_none() && self.player_present && self.player_health <= 0 {
            steps.push("death_screen");
        }

        if self.level_present && !self.pause {
            steps.push("game_mode_tick");
        }

        steps.push("input");
        steps.push("gui_tick");

        if self.is_generating_level {
            return steps;
        } else if !self.signaled_generating_finished {
            steps.push("level_generated");
        }

        if self.level_present && !self.pause {
            steps.push("game_renderer_tick");
            steps.push("level_renderer_tick");
            steps.push("level_tick_entities");
            steps.push("level_tick");
            if self.player_present {
                steps.push("animate_tick");
            }
        }

        steps.push("textures_load_bind");
        let render_behind = self.screen.map(|s| s.render_game_behind).unwrap_or(true);
        if !self.pause && !(self.screen.is_some() && !render_behind) && n_tick == max_tick {
            steps.push("textures_tick");
        }

        steps.push("particles_tick");

        if self.screen.is_some() {
            steps.push("screen_tick");
        }

        steps.push("multitouch_reset");
        steps
    }
}
