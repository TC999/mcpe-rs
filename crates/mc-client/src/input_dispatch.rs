//! 输入事件分发（源 `Minecraft::tickInput` 的桌面鼠标/键盘分支）。
//!
//! 对应 PORT-CLIENT-025：鼠标滚轮切槽、左键 GUI 点击、键盘 `player->setKey` 与
//! `gui.handleKeyPressed`、数字键选槽，以及 F/T/O/L/B/P/U/G/Y 调试键的效果。
//! 触摸分支与 Win32 网络/实体生成分支不在本卡（见任务卡差异记录）。

/// 分发产生的动作（用于对拍与后续接线）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputAction {
    GuiClick(i32, i32),
    SelectSlot(i32),
    SetKey(i32, bool),
    GuiKeyPressed(i32),
    ToggleFlying(bool),
    ToggleThirdPersonView,
    ToggleAmbientOcclusion(bool),
    SetViewDistance(i32),
    ToggleCreativeMode,
    AdvanceTime(i32),
    ResetGraphics,
    Heal(i32),
    OpenArmorScreen,
    ReloadTextures,
}

/// 输入分发所需的世界/玩家状态（`Minecraft` + `Options` + `Inventory` 的子集）。
#[derive(Debug, Clone, PartialEq)]
pub struct InputState {
    pub num_slots: i32,
    pub selected_slot: i32,
    pub is_flying: bool,
    pub no_physics: bool,
    pub third_person_view: bool,
    pub ambient_occlusion: bool,
    pub view_distance: i32,
    pub creative_mode: bool,
    pub level_time: i32,
    pub health: i32,
}

impl Default for InputState {
    fn default() -> Self {
        InputState {
            num_slots: 9,
            selected_slot: 0,
            is_flying: false,
            no_physics: false,
            third_person_view: false,
            ambient_occlusion: false,
            view_distance: 2,
            creative_mode: false,
            level_time: 0,
            health: 20,
        }
    }
}

/// 鼠标事件（只保留分发所需字段）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEventKind {
    LeftDown(i32, i32),
    Wheel(i32),
    Other,
}

/// 键盘事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEventKind {
    Down(i32),
    Up(i32),
}

/// 键码（`Keyboard::` 常用值）。
pub const KEY_W: i32 = 87;
pub const KEY_F: i32 = 70;
pub const KEY_T: i32 = 84;
pub const KEY_O: i32 = 79;
pub const KEY_L: i32 = 76;
pub const KEY_U: i32 = 85;
pub const KEY_B: i32 = 66;
pub const KEY_P: i32 = 80;
pub const KEY_G: i32 = 71;
pub const KEY_Y: i32 = 89;

/// 源 `tickInput` 的鼠标循环（`Minecraft.cpp:659-676`）。
pub fn dispatch_mouse(state: &mut InputState, events: &[MouseEventKind]) -> Vec<InputAction> {
    let mut out = Vec::new();
    for e in events {
        match *e {
            MouseEventKind::LeftDown(x, y) => {
                out.push(InputAction::GuiClick(x, y));
            }
            MouseEventKind::Wheel(dy) => {
                let num_slots = state.num_slots - 1;
                let slot = (state.selected_slot - dy + num_slots) % num_slots;
                state.selected_slot = slot;
                out.push(InputAction::SelectSlot(slot));
            }
            MouseEventKind::Other => {}
        }
    }
    out
}

/// 源 `tickInput` 的键盘循环（`Minecraft.cpp:679-...`）：返回动作并更新状态。
pub fn dispatch_keys(state: &mut InputState, events: &[KeyEventKind]) -> Vec<InputAction> {
    let mut out = Vec::new();
    for e in events {
        let (key, is_pressed) = match *e {
            KeyEventKind::Down(k) => (k, true),
            KeyEventKind::Up(k) => (k, false),
        };
        out.push(InputAction::SetKey(key, is_pressed));
        if !is_pressed {
            continue;
        }
        out.push(InputAction::GuiKeyPressed(key));

        // 数字键选槽（Windows 分支）
        if (b'0' as i32..=b'9' as i32).contains(&key) {
            let digit = key - b'0' as i32;
            let slot = digit - 1;
            if slot >= 0 && slot < state.num_slots - 1 {
                state.selected_slot = slot;
                out.push(InputAction::SelectSlot(slot));
            }
        }

        if key == KEY_F {
            state.is_flying = !state.is_flying;
            state.no_physics = state.is_flying;
            out.push(InputAction::ToggleFlying(state.is_flying));
        }
        if key == KEY_T {
            state.third_person_view = !state.third_person_view;
            out.push(InputAction::ToggleThirdPersonView);
        }
        if key == KEY_O {
            state.ambient_occlusion = !state.ambient_occlusion;
            out.push(InputAction::ToggleAmbientOcclusion(state.ambient_occlusion));
        }
        if key == KEY_L {
            state.view_distance = (state.view_distance + 1) % 4;
            out.push(InputAction::SetViewDistance(state.view_distance));
        }
        if key == KEY_U {
            state.health += 100;
            out.push(InputAction::ResetGraphics);
            out.push(InputAction::Heal(100));
        }
        if key == KEY_B || key == 108 {
            state.creative_mode = !state.creative_mode;
            out.push(InputAction::ToggleCreativeMode);
        }
        if key == KEY_P {
            state.level_time += 1000;
            out.push(InputAction::AdvanceTime(1000));
        }
        if key == KEY_G {
            out.push(InputAction::OpenArmorScreen);
        }
        if key == KEY_Y {
            state.health = 2;
            out.push(InputAction::ReloadTextures);
            out.push(InputAction::Heal(2));
        }
    }
    out
}
