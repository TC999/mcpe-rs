//! 桌面窗口与输入事件泵（PORT-WORLD-044 / S1 实机验收）。
//!
//! 源平台层：cpp/handheld/src/platform/windows（EglContext + AppPlatform_windows）与
//! main.cpp 的 win32 消息循环。本模块只做 **窗口生命周期 + 事件归一化**，
//! 不碰 GL/wgpu（渲染后端由 mc-render 提供），也不持有游戏状态。
//!
//! 行为规格见 docs/rewrite/tasks/PORT-WORLD-044.md。

use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

/// 源窗口标题（main.cpp：Minecraft）。
pub const WINDOW_TITLE: &str = "Minecraft";
/// 默认窗口尺寸（源 800x480 竖屏逻辑分辨率按设备缩放；桌面取 1024x640）。
pub const DEFAULT_WIDTH: u32 = 1024;
pub const DEFAULT_HEIGHT: u32 = 640;

/// 归一化输入事件（与 winit 解耦，便于无窗口测试）。
#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    /// 键按下/抬起；key 为源 Keyboard 的字符/虚拟键码（见 key_to_mcpe）。
    Key { key: i32, pressed: bool },
    /// 鼠标按键（0=左 1=右 2=中）。
    MouseButton { button: i32, pressed: bool },
    /// 鼠标移动（像素增量，源 Mouse.getDX/DY）。
    MouseMotion { dx: f32, dy: f32 },
    /// 鼠标绝对位置（物理像素；源 Mouse.getX/Y，PORT-NET-134 窗口屏幕 UI 需要）。
    CursorMoved { x: f32, y: f32 },
    /// 滚轮（正值 = 向上，源 Mouse.getEventDWheel 语义）。
    Wheel { delta: f32 },
    /// 字符输入（源 Keyboard 的 char 事件）。
    Char { ch: char },
    /// 窗口尺寸变化（逻辑像素）。
    Resize { width: u32, height: u32 },
    /// 请求关闭（ESC 在游戏中由屏幕栈处理；此处仅窗口关闭/退出）。
    CloseRequested,
    /// 帧结束（每轮 RedrawRequested）。
    Redraw,
}

/// 源 Keyboard 的键码（Keyboard.cpp 的 KEY_* 常量）。
pub mod key {
    pub const BACKSPACE: i32 = 8;
    pub const TAB: i32 = 9;
    pub const ENTER: i32 = 13;
    pub const SHIFT: i32 = 16;
    pub const CONTROL: i32 = 17;
    pub const ESCAPE: i32 = 27;
    pub const SPACE: i32 = 32;
    pub const LEFT: i32 = 37;
    pub const UP: i32 = 38;
    pub const RIGHT: i32 = 39;
    pub const DOWN: i32 = 40;
    /// 源 KEY_F = 'F'（input_dispatch 的飞行开关）。
    pub const F: i32 = b'F' as i32;
    pub const T: i32 = b'T' as i32;
    pub const O: i32 = b'O' as i32;
    pub const L: i32 = b'L' as i32;
    pub const U: i32 = b'U' as i32;
    pub const B: i32 = b'B' as i32;
    pub const P: i32 = b'P' as i32;
    pub const G: i32 = b'G' as i32;
    pub const Y: i32 = b'Y' as i32;
    pub const W: i32 = b'W' as i32;
    pub const A: i32 = b'A' as i32;
    pub const S: i32 = b'S' as i32;
    pub const D: i32 = b'D' as i32;
}

/// winit 物理键 → 源键码（只映射游戏用到的键；未映射返回 None）。
///
/// 源 Keyboard 用 ASCII 大写字母与方向/控制键常量（Keyboard.cpp），
/// 本函数保持同一编码，使 mc-client::input_dispatch 可直接消费。
pub fn key_to_mcpe(code: KeyCode) -> Option<i32> {
    Some(match code {
        KeyCode::Escape => key::ESCAPE,
        KeyCode::Space => key::SPACE,
        KeyCode::Enter => key::ENTER,
        KeyCode::Tab => key::TAB,
        KeyCode::Backspace => key::BACKSPACE,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => key::SHIFT,
        KeyCode::ControlLeft | KeyCode::ControlRight => key::CONTROL,
        KeyCode::ArrowLeft => key::LEFT,
        KeyCode::ArrowRight => key::RIGHT,
        KeyCode::ArrowUp => key::UP,
        KeyCode::ArrowDown => key::DOWN,
        KeyCode::KeyA => key::A,
        KeyCode::KeyB => key::B,
        KeyCode::KeyD => key::D,
        KeyCode::KeyF => key::F,
        KeyCode::KeyG => key::G,
        KeyCode::KeyL => key::L,
        KeyCode::KeyO => key::O,
        KeyCode::KeyP => key::P,
        KeyCode::KeyS => key::S,
        KeyCode::KeyT => key::T,
        KeyCode::KeyU => key::U,
        KeyCode::KeyW => key::W,
        KeyCode::KeyY => key::Y,
        KeyCode::Digit0 => b'0' as i32,
        KeyCode::Digit1 => b'1' as i32,
        KeyCode::Digit2 => b'2' as i32,
        KeyCode::Digit3 => b'3' as i32,
        KeyCode::Digit4 => b'4' as i32,
        KeyCode::Digit5 => b'5' as i32,
        KeyCode::Digit6 => b'6' as i32,
        KeyCode::Digit7 => b'7' as i32,
        KeyCode::Digit8 => b'8' as i32,
        KeyCode::Digit9 => b'9' as i32,
        _ => return None,
    })
}

/// 平台应用钩子：宿主（mc-client）实现这些回调。
///
/// 窗口以 `Arc<Window>` 传入：wgpu 的 `create_surface` 需要 `'static` 句柄，
/// 而 winit 的 `Window` 不是 `Clone`。
pub trait PlatformApp {
    /// 窗口创建完成（首帧前调用一次）。
    fn on_window_created(&mut self, window: &Arc<Window>);
    /// 处理一条归一化输入事件。
    fn on_input(&mut self, event: InputEvent);
    /// 渲染一帧。
    fn on_redraw(&mut self, window: &Arc<Window>);
    /// 是否显示系统光标（源 `Minecraft::releaseMouse` 的屏幕模式；默认隐藏）。
    fn wants_cursor_visible(&self) -> bool {
        false
    }
    /// 是否抓取鼠标（源 `Minecraft::grabMouse`：游戏内抓取，屏幕模式释放；默认抓取）。
    fn wants_cursor_grab(&self) -> bool {
        true
    }
}

/// winit 事件循环的适配器。
pub struct WindowRunner<A: PlatformApp> {
    app: A,
    window: Option<Arc<Window>>,
    /// 上一次鼠标位置（源 Mouse 的 lastX/lastY），用于算增量。
    last_cursor: Option<(f64, f64)>,
    /// 最近一次应用的光标状态（visible, grabbed），避免每帧重复调用 winit。
    cursor_state: Option<(bool, bool)>,
}

impl<A: PlatformApp> WindowRunner<A> {
    pub fn new(app: A) -> Self {
        WindowRunner {
            app,
            window: None,
            last_cursor: None,
            cursor_state: None,
        }
    }

    /// 创建并运行事件循环（阻塞直到窗口关闭）。返回是否正常退出。
    pub fn run(mut self) -> Result<(), winit::error::EventLoopError> {
        let event_loop = EventLoop::new()?;
        event_loop.set_control_flow(ControlFlow::Poll);
        event_loop.run_app(&mut self)
    }

    /// 应用应用层要求的光标可见性/抓取状态（源 `Minecraft::grabMouse`/`releaseMouse`）。
    fn apply_cursor_state(&mut self, window: &Arc<Window>) {
        let visible = self.app.wants_cursor_visible();
        let grab = self.app.wants_cursor_grab();
        if self.cursor_state == Some((visible, grab)) {
            return;
        }
        self.cursor_state = Some((visible, grab));
        window.set_cursor_visible(visible);
        // 源 GrabMouse：进入游戏后锁定指针（Windows 仅支持 Confined）
        let _ = window.set_cursor_grab(if grab {
            winit::window::CursorGrabMode::Confined
        } else {
            winit::window::CursorGrabMode::None
        });
    }
}

impl<A: PlatformApp> ApplicationHandler for WindowRunner<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(WINDOW_TITLE)
            .with_inner_size(LogicalSize::new(
                DEFAULT_WIDTH as f64,
                DEFAULT_HEIGHT as f64,
            ));
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("创建窗口失败（无图形环境？）"),
        );
        self.app.on_window_created(&window);
        // 源 GrabMouse / releaseMouse：按应用当前是否需要屏幕光标应用状态。
        self.apply_cursor_state(&window);
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.app.on_input(InputEvent::CloseRequested);
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                self.app.on_input(InputEvent::Resize {
                    width: size.width,
                    height: size.height,
                });
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if let Some(key) = key_to_mcpe(code) {
                        self.app.on_input(InputEvent::Key {
                            key,
                            pressed: event.state == ElementState::Pressed,
                        });
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    MouseButton::Middle => 2,
                    MouseButton::Back | MouseButton::Forward | MouseButton::Other(_) => return,
                };
                self.app.on_input(InputEvent::MouseButton {
                    button: b,
                    pressed: state == ElementState::Pressed,
                });
            }
            WindowEvent::CursorMoved { position, .. } => {
                // 屏幕 UI 的鼠标坐标（PORT-NET-134）：物理像素绝对位置；
                // 游戏内仍用 DeviceEvent::MouseMotion 的原始增量（见 device_event）。
                self.last_cursor = Some((position.x, position.y));
                self.app.on_input(InputEvent::CursorMoved {
                    x: position.x as f32,
                    y: position.y as f32,
                });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                self.app.on_input(InputEvent::Wheel { delta: d });
            }
            WindowEvent::RedrawRequested => {
                if let Some(window) = &self.window {
                    self.app.on_redraw(window);
                }
                self.app.on_input(InputEvent::Redraw);
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        // 源 Mouse.getDX/DY 是相对位移：winit 的 DeviceEvent::MouseMotion 直接提供原始增量，
        // 避免 CursorMoved 在指针锁定时被窗口边界截断（差异登记：未做灵敏度缩放）。
        if let DeviceEvent::MouseMotion { delta } = event {
            let (dx, dy) = delta;
            if dx != 0.0 || dy != 0.0 {
                self.app.on_input(InputEvent::MouseMotion {
                    dx: dx as f32,
                    dy: dy as f32,
                });
            }
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = self.window.clone() {
            self.apply_cursor_state(&window);
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_mapping_covers_game_keys() {
        assert_eq!(key_to_mcpe(KeyCode::KeyF), Some(b'F' as i32));
        assert_eq!(key_to_mcpe(KeyCode::Digit9), Some(b'9' as i32));
        assert_eq!(key_to_mcpe(KeyCode::Escape), Some(27));
        assert_eq!(key_to_mcpe(KeyCode::ArrowUp), Some(38));
        assert_eq!(key_to_mcpe(KeyCode::F1), None, "未映射键返回 None");
    }

    #[test]
    fn key_constants_match_source_keyboard() {
        assert_eq!(key::ESCAPE, 27);
        assert_eq!(key::SPACE, 32);
        assert_eq!(key::F, b'F' as i32);
    }
}
