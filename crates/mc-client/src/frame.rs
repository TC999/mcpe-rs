//! 单帧编排（源 `GameRenderer::render(float a)`，`GameRenderer.cpp:124-222`）。
//!
//! 对应 PORT-CLIENT-018：鼠标转头（灵敏度曲线）、鼠标坐标换算、
//! 关卡渲染 / HUD / GUI-only 三路分支、输入渲染与屏幕渲染收尾。
//! `tick()` 里 `pow(|rot|,1.2)` 的累积值由调用方传入（见任务卡 OPEN-Q-1）。

use crate::app::ScreenFlags;

/// 帧间状态（源 `GameRenderer` 的 `_rotX/_rotY/_lastTickT`）。
#[derive(Debug, Clone, Default)]
pub struct FrameState {
    pub rot_x: f32,
    pub rot_y: f32,
    pub rot_x_last: f32,
    pub rot_y_last: f32,
    pub last_tick_t: f32,
}

/// 一帧的输入条件。
#[derive(Debug, Clone)]
pub struct FrameInput {
    pub a: f32,
    /// 源 `_tick`（秒级浮点，由 `GameRenderer::tick` 递增）。
    pub tick: f32,
    pub sensitivity: f32,
    pub invert_y_mouse: bool,
    pub mouse_xd: f32,
    pub mouse_yd: f32,
    pub mouse_grabbed: bool,
    pub has_player: bool,
    pub screen: Option<ScreenFlags>,
    pub level_generated: bool,
    pub keep_pic: i32,
    pub hide_gui: bool,
    pub has_input_holder: bool,
    pub has_player_input: bool,
    pub touchscreen: bool,
    /// 触摸屏下第一活跃指针（`None` → 鼠标坐标为 -9999）。
    pub touch_pointer: Option<(f32, f32)>,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub inv_gui_scale: f32,
}

impl Default for FrameInput {
    fn default() -> Self {
        FrameInput {
            a: 0.0,
            tick: 0.0,
            sensitivity: 0.5,
            invert_y_mouse: false,
            mouse_xd: 0.0,
            mouse_yd: 0.0,
            mouse_grabbed: true,
            has_player: true,
            screen: None,
            level_generated: true,
            keep_pic: -1,
            hide_gui: false,
            has_input_holder: true,
            has_player_input: true,
            touchscreen: false,
            touch_pointer: None,
            mouse_x: 100.0,
            mouse_y: 50.0,
            inv_gui_scale: 1.0 / 3.0,
        }
    }
}

/// 一帧的执行轨迹。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FramePlan {
    pub steps: Vec<&'static str>,
    /// `player->turn(deltaT*x, deltaT*y*yAxis)` 的两个参数。
    pub turn: Option<(f32, f32)>,
    pub x_mouse: i32,
    pub y_mouse: i32,
    pub use_screen_scissor: bool,
    pub has_cleared_color_buffer: bool,
    pub has_setup_gui_screen: bool,
    pub sleep_ms: i32,
}

/// 源 `GameRenderer::render`（`GameRenderer.cpp:124-222`）。
pub fn render_frame(state: &mut FrameState, input: &FrameInput) -> FramePlan {
    let mut plan = FramePlan::default();

    if input.has_player && input.mouse_grabbed {
        plan.steps.push("poll_mouse");
        let ss = input.sensitivity * 0.6 + 0.2;
        let sens = (ss * ss * ss) * 8.0;
        let xo = input.mouse_xd * sens * 4.0;
        let yo = input.mouse_yd * sens * 4.0;

        let now = input.tick + input.a;
        let mut delta_t = now - state.last_tick_t;
        if delta_t > 3.0 {
            delta_t = 3.0;
        }
        state.last_tick_t = now;

        state.rot_x += xo;
        state.rot_y += yo;

        let y_axis = if input.invert_y_mouse {
            1.0f32
        } else {
            -1.0f32
        };
        let screen_covering = input.screen.map(|s| !s.pass_events).unwrap_or(false);
        if !screen_covering {
            plan.turn = Some((
                delta_t * state.rot_x_last,
                delta_t * state.rot_y_last * y_axis,
            ));
            plan.steps.push("turn");
        }
    }

    let mut x_mouse = (input.mouse_x * input.inv_gui_scale) as i32;
    let mut y_mouse = (input.mouse_y * input.inv_gui_scale) as i32;
    if input.touchscreen {
        match input.touch_pointer {
            Some((px, py)) => {
                x_mouse = (px * input.inv_gui_scale) as i32;
                y_mouse = (py * input.inv_gui_scale) as i32;
            }
            None => {
                x_mouse = -9999;
                y_mouse = -9999;
            }
        }
    }
    plan.x_mouse = x_mouse;
    plan.y_mouse = y_mouse;

    if input.level_generated {
        if input.keep_pic < 0 {
            let render_behind = input.screen.map(|s| s.render_game_behind).unwrap_or(true);
            if !(input.screen.is_some() && !render_behind) {
                // `screen->hasClippingArea` 恒为 false（基类实现）
                plan.steps.push("render_level");
                plan.has_cleared_color_buffer = true;

                if !input.hide_gui {
                    plan.steps.push("setup_gui_screen");
                    plan.has_setup_gui_screen = true;
                    plan.steps.push("hud_render");
                }
            }
        }
    } else {
        plan.steps.push("viewport_reset");
        plan.steps.push("gui_screen_clear");
        plan.has_setup_gui_screen = true;
        plan.has_cleared_color_buffer = true;
    }

    if !plan.has_setup_gui_screen {
        plan.steps.push("setup_gui_screen");
        plan.has_setup_gui_screen = true;
    }

    if input.has_player && input.screen.is_none() {
        if input.has_input_holder {
            plan.steps.push("input_holder_render");
        }
        if input.has_player_input {
            plan.steps.push("player_input_render");
        }
    }

    if let Some(screen) = input.screen {
        plan.steps.push("screen_render");
        if !screen.is_in_game {
            plan.sleep_ms = 15;
            plan.steps.push("screen_sleep");
        }
    }
    plan
}

/// 源 `GameRenderer::tick` 中 `_rotX/_rotY` 的累积与清零（`pow` 部分由调用方提供）。
pub fn accumulate_rotation(state: &mut FrameState, mouse_xd: f32, mouse_yd: f32, sensitivity: f32) {
    let ss = sensitivity * 0.6 + 0.2;
    let sens = (ss * ss * ss) * 8.0;
    state.rot_x += mouse_xd * sens * 4.0;
    state.rot_y += mouse_yd * sens * 4.0;
}

/// 源 `GameRenderer::tick` 末尾：清零累积旋转。
pub fn reset_rotation(state: &mut FrameState) {
    state.rot_x = 0.0;
    state.rot_y = 0.0;
}
