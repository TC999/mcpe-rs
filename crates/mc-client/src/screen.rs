//! 屏幕基座（源 `client/gui/Screen.cpp` 的纯几何/坐标部分）。
//!
//! 对应 PORT-CLIENT-003。`Minecraft` 未移植，屏幕尺寸与「关卡已生成」标志作为输入。

use crate::button::Button;
use crate::gui2d::GuiComponent;
use mc_render::tesselator::{Tesselator, Vertex};

/// 源 `Screen`（`Screen.h`）的尺寸、坐标基座与组件集合。
#[derive(Debug, Clone)]
pub struct Screen {
    pub width: i32,
    pub height: i32,
    /// 源 `minecraft->isLevelGenerated()`。
    pub level_generated: bool,
    /// 源 `minecraft->width` / `minecraft->height`（事件坐标换算用）。
    pub mc_width: i32,
    pub mc_height: i32,

    pub buttons: Vec<Button>,
    /// 下标指向 `buttons`。
    pub tab_buttons: Vec<usize>,
    pub text_boxes: Vec<TextBox>,
    pub tab_button_index: i32,
    pub clicked_button: Option<usize>,
}

impl Default for Screen {
    fn default() -> Self {
        Self::new(1, 1)
    }
}

impl Screen {
    pub fn new(width: i32, height: i32) -> Self {
        Screen {
            width,
            height,
            level_generated: false,
            mc_width: width,
            mc_height: height,
            buttons: Vec::new(),
            tab_buttons: Vec::new(),
            text_boxes: Vec::new(),
            tab_button_index: 0,
            clicked_button: None,
        }
    }

    /// 源 `Screen::toGUICoordinate`（`Screen.cpp:243-246`）。
    pub fn to_gui_coordinate(&self, x: i32, y: i32) -> (i32, i32) {
        (
            x * self.width / self.mc_width,
            y * self.height / self.mc_height - 1,
        )
    }

    /// 源 `Screen::renderBackground(vo)`（`Screen.cpp:100-110`）：已生成关卡 → 渐变遮罩，否则泥土背景。
    pub fn render_background(&self, vo: i32, t: &mut Tesselator) -> Vec<Vertex> {
        let g = GuiComponent::new();
        if self.level_generated {
            g.fill_gradient_int(
                0,
                0,
                self.width,
                self.height,
                0xc010_1010u32 as i32,
                0xd010_1010u32 as i32,
                t,
            )
        } else {
            self.render_dirt_background(vo, t)
        }
    }

    /// 源 `Screen::renderDirtBackground(vo)`（`Screen.cpp:112-128`）：32 像素平铺。
    pub fn render_dirt_background(&self, vo: i32, t: &mut Tesselator) -> Vec<Vertex> {
        let s = 32.0f32;
        let fvo = vo as f32;
        let w = self.width as f32;
        let h = self.height as f32;

        t.begin_quads();
        t.color_rgb_packed(0x40_40_40);
        t.vertex_uv(0.0, h, 0.0, 0.0, h / s + fvo);
        t.vertex_uv(w, h, 0.0, w / s, h / s + fvo);
        t.vertex_uv(w, 0.0, 0.0, w / s, 0.0 + fvo);
        t.vertex_uv(0.0, 0.0, 0.0, 0.0, 0.0 + fvo);
        t.end()
    }
}
/// `Screen::keyPressed` 的返回值（源中通过 `minecraft->setScreen`/`buttonClicked` 产生副作用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    None,
    /// 源 `KEY_ESCAPE` → `minecraft->setScreen(NULL)`。
    CloseScreen,
    /// 源 `buttonClicked(tabButtons[index])`。
    Activate(usize),
}

impl Screen {
    /// 源 `Screen::updateTabButtonSelection`（`Screen.cpp:206-217`）：触摸屏不处理。
    pub fn update_tab_button_selection(&mut self, touchscreen: bool) {
        if touchscreen {
            return;
        }
        for (i, &bi) in self.tab_buttons.clone().iter().enumerate() {
            if let Some(b) = self.buttons.get_mut(bi) {
                b.selected = i as i32 == self.tab_button_index;
            }
        }
    }

    /// 源 `Screen::keyPressed`（`Screen.cpp:160-204`）的按键/Tab 部分。
    pub fn key_pressed(
        &mut self,
        event_key: i32,
        key_escape: i32,
        key_menu_next: i32,
        key_menu_previous: i32,
        key_menu_ok: i32,
        touchscreen: bool,
    ) -> KeyAction {
        if event_key == key_escape {
            return KeyAction::CloseScreen;
        }
        if touchscreen {
            return KeyAction::None;
        }
        let tab_count = self.tab_buttons.len() as i32;
        if tab_count == 0 {
            return KeyAction::None;
        }
        let mut action = KeyAction::None;
        if event_key == key_menu_next {
            self.tab_button_index += 1;
            if self.tab_button_index == tab_count {
                self.tab_button_index = 0;
            }
        }
        if event_key == key_menu_previous {
            self.tab_button_index -= 1;
            if self.tab_button_index == -1 {
                self.tab_button_index = tab_count - 1;
            }
        }
        if event_key == key_menu_ok {
            let idx = self.tab_button_index as usize;
            if let Some(&bi) = self.tab_buttons.get(idx) {
                if self.buttons.get(bi).map(|b| b.elem.active).unwrap_or(false) {
                    action = KeyAction::Activate(bi);
                }
            }
        }
        self.update_tab_button_selection(touchscreen);
        action
    }

    /// 源 `Screen::mouseClicked`（`Screen.cpp:219-243`）：左键遍历，命中即按下并记住。
    pub fn mouse_clicked(&mut self, x: i32, y: i32, button_num: i32, action_left: i32) {
        if button_num != action_left {
            return;
        }
        for i in 0..self.buttons.len() {
            if self.buttons[i].clicked(x, y) {
                self.buttons[i].set_pressed();
                self.clicked_button = Some(i);
            }
        }
    }

    /// 源 `Screen::mouseReleased`（`Screen.cpp:245-266`）：仅当同一按钮再次命中才激活。
    /// 返回被激活的按钮下标（源 `buttonClicked`）。
    pub fn mouse_released(
        &mut self,
        x: i32,
        y: i32,
        button_num: i32,
        action_left: i32,
    ) -> Option<usize> {
        let clicked = self.clicked_button;
        if clicked.is_none() || button_num != action_left {
            return None;
        }
        let ci = clicked.unwrap();
        let mut activated = None;
        for i in 0..self.buttons.len() {
            if ci == i && self.buttons[i].clicked(x, y) {
                activated = Some(i);
                self.buttons[i].released();
            }
        }
        self.clicked_button = None;
        activated
    }

    /// 源 `Screen::lostFocus`（`Screen.cpp:236-241`）：所有 TextBox 失焦。
    pub fn lost_focus(&mut self) {
        for tb in self.text_boxes.iter_mut() {
            tb.lose_focus();
        }
    }
}

/// 源 `TextBox`（`components/TextBox.cpp`）：本版本 `render` 为空，仅维护焦点。
#[derive(Debug, Clone)]
pub struct TextBox {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub text: String,
    pub focused: bool,
}

impl TextBox {
    pub fn new(id: i32, x: i32, y: i32, w: i32, h: i32, text: &str) -> Self {
        TextBox {
            id,
            x,
            y,
            w,
            h,
            text: text.to_string(),
            focused: false,
        }
    }

    /// 源 `setFocus`：未聚焦时聚焦（`platform->showKeyboard()` 省略）。
    pub fn set_focus(&mut self) {
        if !self.focused {
            self.focused = true;
        }
    }

    /// 源 `loseFocus`：已聚焦时失焦并返回 true。
    pub fn lose_focus(&mut self) -> bool {
        if self.focused {
            self.focused = false;
            true
        } else {
            false
        }
    }
}
