//! HUD 几何与槽位文字（源 `client/gui/Gui.cpp` 的纯逻辑部分）。
//!
//! 对应 PORT-CLIENT-007：槽位命中/位置、矩形区域、像素对齐、数量文本（含 "99+"）
//! 与「选中物品名」淡出文字。`Minecraft`/`Inventory`/`ItemRenderer` 作为输入。

use crate::font::Font;
use mc_render::tesselator::{Tesselator, Vertex};

/// HUD 布局上下文。
#[derive(Debug, Clone, Copy)]
pub struct HudLayout {
    pub num_slots: i32,
    pub mc_width: i32,
    pub mc_height: i32,
    pub inv_gui_scale: f32,
    pub gui_scale: f32,
}

impl Default for HudLayout {
    fn default() -> Self {
        HudLayout {
            num_slots: 9,
            mc_width: 640,
            mc_height: 480,
            inv_gui_scale: 1.0 / 3.0,
            gui_scale: 1.0f32 / (1.0f32 / 3.0f32),
        }
    }
}

impl HudLayout {
    /// 源 `Gui::getSlotIdAt`（`Gui.cpp:129-145`）。
    pub fn get_slot_id_at(&self, x: i32, y: i32) -> i32 {
        let screen_width = (self.mc_width as f32 * self.inv_gui_scale) as i32;
        let screen_height = (self.mc_height as f32 * self.inv_gui_scale) as i32;
        let x = (x as f32 * self.inv_gui_scale) as i32;
        let y = (y as f32 * self.inv_gui_scale) as i32;

        if y < screen_height - 16 - 3 || y > screen_height {
            return -1;
        }

        let x_base = 2 + screen_width / 2 - self.num_slots * 10;
        let x_rel = x - x_base;
        if x_rel < 0 {
            return -1;
        }
        let slot = x_rel / 20;
        if (0..self.num_slots).contains(&slot) {
            slot
        } else {
            -1
        }
    }

    /// 源 `Gui::getSlotPos`（`Gui.cpp:160-166`）。
    pub fn get_slot_pos(&self, slot: i32) -> (i32, i32) {
        let screen_width = (self.mc_width as f32 * self.inv_gui_scale) as i32;
        let screen_height = (self.mc_height as f32 * self.inv_gui_scale) as i32;
        (
            screen_width / 2 - self.num_slots * 10 + slot * 20,
            screen_height - 22,
        )
    }

    /// 源 `Gui::getRectangleArea`（`Gui.cpp:168-179`）→ (x0, y0, x1, y1)。
    pub fn get_rectangle_area(&self, extend_side: i32) -> (f32, f32, f32, f32) {
        const SPACING: i32 = 3;
        let p_center_x = 2.0f32 + (self.mc_width / 2) as f32;
        let p_half_width = (1.0f32 + (self.num_slots * 10 + SPACING) as f32) * self.gui_scale;
        let p_height = (22 + SPACING) as f32 * self.gui_scale;
        let h = self.mc_height as f32;

        if extend_side < 0 {
            (0.0, h - p_height, p_center_x + p_half_width + 2.0, h)
        } else if extend_side > 0 {
            (
                p_center_x - p_half_width,
                h - p_height,
                self.mc_width as f32,
                h,
            )
        } else {
            (
                p_center_x - p_half_width,
                h - p_height,
                p_center_x + p_half_width + 2.0,
                h,
            )
        }
    }

    /// 源 `Gui::floorAlignToScreenPixel`（`Gui.cpp:420-422`）。
    pub fn floor_align_to_screen_pixel(&self, v: f32) -> f32 {
        (v * self.gui_scale) as i32 as f32 * self.inv_gui_scale
    }
}

/// 源 `Gui::itemCountItoa`（`Gui.cpp:424-446`）：1 位/2 位/`99+`。
pub fn item_count_itoa(count: i32) -> Vec<u8> {
    if count < 0 {
        return Vec::new();
    }
    if count < 10 {
        vec![b'0' + count as u8]
    } else if count < 100 {
        let digit = count / 10;
        vec![b'0' + digit as u8, b'0' + (count - digit * 10) as u8]
    } else {
        vec![b'9', b'9', b'+']
    }
}

/// 源 `Gui::cubeSmoothStep`（`Gui.cpp:495-499`）：`p*p*(3-2p)`（min/max 未使用）。
pub fn cube_smooth_step(percentage: f32) -> f32 {
    percentage * percentage * (3.0 - 2.0 * percentage)
}

fn draw_shadow_bytes(
    font: &Font,
    t: &mut Tesselator,
    bytes: &[u8],
    x: f32,
    y: f32,
    color: i32,
) -> Vec<Vertex> {
    let mut out = font.draw_slow_bytes(t, bytes, x + 1.0, y + 1.0, color, true);
    out.extend(font.draw_slow_bytes(t, bytes, x, y, color, false));
    out
}

/// 源 `Gui::renderSlotText`（`Gui.cpp:304-324`）：数量文本（含 `(char)157` 无穷符号）。
pub fn render_slot_text(
    font: &Font,
    t: &mut Tesselator,
    count: i32,
    has_finite: bool,
    x: f32,
    y: f32,
    shadow: bool,
) -> Option<Vec<Vertex>> {
    if count <= 1 {
        return None;
    }
    let bytes = if has_finite {
        item_count_itoa(count)
    } else {
        vec![157u8]
    };
    let color = if count > 0 {
        0xffcc_ccccu32 as i32
    } else {
        0x60cc_ccccu32 as i32
    };
    Some(if shadow {
        draw_shadow_bytes(font, t, &bytes, x, y, color)
    } else {
        font.draw_slow_bytes(t, &bytes, x, y, color, false)
    })
}

/// 源 `Gui::renderOnSelectItemNameText`（`Gui.cpp:652-668`）：返回 (alpha, 顶点)。
#[allow(clippy::too_many_arguments)]
pub fn render_on_select_item_name_text(
    font: &Font,
    t: &mut Tesselator,
    overlay_time: f32,
    name: &str,
    screen_width: i32,
    y_slot: i32,
) -> Option<(i32, Vec<Vertex>)> {
    if overlay_time >= 1.0 {
        return None;
    }
    let x = (screen_width / 2 - font.width(name) / 2) as f32;
    let y = (y_slot - 22) as f32;
    let mut alpha = 255i32;
    if overlay_time > 0.75 {
        let time = 0.25f32 - (overlay_time - 0.75f32);
        let percentage = cube_smooth_step(time * 4.0);
        alpha = (percentage * 255.0) as i32;
    }
    if alpha == 0 {
        return Some((0, Vec::new()));
    }
    let color = 0x00ff_ffffi32.wrapping_add(alpha << 24);
    let verts = draw_shadow_bytes(font, t, name.as_bytes(), x, y, color);
    Some((alpha, verts))
}
// ---------- HUD 总装与消息队列（PORT-CLIENT-010）----------

use mc_core::consts::TICKS_PER_SECOND;

/// 源 `GuiMessage`。
#[derive(Debug, Clone, PartialEq)]
pub struct GuiMessage {
    pub text: String,
    pub ticks: i32,
}

/// 源 `Gui` 中与 HUD 绘制/消息相关的状态。
#[derive(Debug, Clone)]
pub struct GuiState {
    pub overlay_message_time: i32,
    pub tick_count: i32,
    pub item_name_overlay_time: f32,
    pub messages: Vec<GuiMessage>,
    pub max_message_width: i32,
    /// 源 `blitOffset`（HUD 的 2D 深度偏移）。
    pub blit_offset: f32,
}

impl Default for GuiState {
    fn default() -> Self {
        GuiState {
            overlay_message_time: 0,
            tick_count: 0,
            item_name_overlay_time: 0.0,
            messages: Vec::new(),
            max_message_width: 120,
            blit_offset: 0.0,
        }
    }
}

/// 源 `Gui::tick`（`Gui.cpp:221-232`）：返回是否调用了 `tickItemDrop`。
pub fn gui_tick(g: &mut GuiState, creative: bool) -> bool {
    if g.overlay_message_time > 0 {
        g.overlay_message_time -= 1;
    }
    g.tick_count += 1;
    if g.item_name_overlay_time < 2.0 {
        g.item_name_overlay_time += 1.0 / TICKS_PER_SECOND as f32;
    }
    for m in g.messages.iter_mut() {
        m.ticks += 1;
    }
    !creative
}

/// 源 `Gui::addMessage`（`Gui.cpp:234-254`）：按像素宽度折行、前插、上限 30 条。
pub fn add_message(g: &mut GuiState, font: &Font, mut string: String) {
    while font.width(&string) > g.max_message_width {
        let bytes = string.as_bytes();
        let mut i = 1usize;
        while i < bytes.len() && font.width(&string[0..i + 1]) <= g.max_message_width {
            i += 1;
        }
        let rest = string[i..].to_string();
        let head = string[..i].to_string();
        add_message(g, font, head);
        string = rest;
    }
    g.messages.insert(
        0,
        GuiMessage {
            text: string,
            ticks: 0,
        },
    );
    while g.messages.len() > 30 {
        g.messages.pop();
    }
}

/// HUD 绘制的输入条件（源 `Minecraft`/`GameMode`/`Player`）。
#[derive(Debug, Clone, Copy)]
pub struct HudFrameInput {
    pub has_level: bool,
    pub has_player: bool,
    pub can_hurt_player: bool,
    pub sleep_timer: i32,
    pub touchscreen: bool,
    pub width: i32,
    pub height: i32,
    pub inv_gui_scale: f32,
}

/// 一帧 HUD 的轨迹。
#[derive(Debug, Clone, PartialEq)]
pub struct HudFrame {
    pub screen_width: i32,
    pub screen_height: i32,
    pub y_slot: i32,
    pub blit_offset: f32,
    pub steps: Vec<&'static str>,
}

/// 源 `Gui::render`（`Gui.cpp:61-126`）。`renderProgressIndicator` 的几何另行成卡。
pub fn hud_render_steps(input: &HudFrameInput) -> Option<HudFrame> {
    if !input.has_level || !input.has_player {
        return None;
    }

    let screen_width = (input.width as f32 * input.inv_gui_scale) as i32;
    let screen_height = (input.height as f32 * input.inv_gui_scale) as i32;
    let blit_offset = -90.0f32;
    let mut steps: Vec<&'static str> = Vec::new();

    steps.push("progress_indicator");

    let y_slot = screen_height - 16 - 3;

    if input.can_hurt_player {
        steps.push("hearts");
        steps.push("bubbles");
    }

    if input.sleep_timer > 0 {
        steps.push("sleep_animation");
    }

    steps.push("toolbar");
    steps.push("chat_messages");
    steps.push("item_name");

    Some(HudFrame {
        screen_width,
        screen_height,
        y_slot,
        blit_offset,
        steps,
    })
}

/// 便于测试：从 `HudLayout` 构造输入。
pub fn frame_input_from(layout: &HudLayout) -> HudFrameInput {
    HudFrameInput {
        has_level: false,
        has_player: false,
        can_hurt_player: false,
        sleep_timer: 0,
        touchscreen: false,
        width: layout.mc_width,
        height: layout.mc_height,
        inv_gui_scale: layout.inv_gui_scale,
    }
}
