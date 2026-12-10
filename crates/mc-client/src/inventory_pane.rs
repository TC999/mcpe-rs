//! 物品栏面板（源 `gui/components/InventoryPane.cpp` 的渲染决策与交互）。
//!
//! 对应 PORT-CLIENT-029：槽位颜色（禁用灰 / 拾取闪烁 / 空栈半透明）、标记进度条、
//! 滚动条填充、`onSelect` 的门禁与闪烁计时、计数文本位置。

use mc_render::tesselator::{Tesselator, Vertex};

/// 源 `GUI_SCALE` 与 `InvGuiScale` 的组合（`Gui::GuiScale`、`Gui::InvGuiScale`）。
#[derive(Debug, Clone, Copy)]
pub struct GuiScale {
    pub scale: f32,
    pub inv_scale: f32,
}

impl Default for GuiScale {
    fn default() -> Self {
        GuiScale {
            scale: 3.0,
            inv_scale: 1.0 / 3.0,
        }
    }
}

impl GuiScale {
    /// 源 `Gui::floorAlignToScreenPixel`。
    pub fn floor_align(&self, v: f32) -> f32 {
        (v * self.scale) as i32 as f32 * self.inv_scale
    }
}

/// 单个槽位的着色决策（源 `renderBatch` 的颜色分支）。
///
/// 返回 `(r, g, b, a)`；`last_item_ticks > 0` 且该槽位是最近拾取时按 `255 - ticks*15` 闪烁。
pub fn slot_color(
    allowed: bool,
    last_item_ticks: i32,
    is_last_item: bool,
    count: i32,
) -> (u8, u8, u8, u8) {
    if !allowed {
        return (64, 64, 64, 255);
    }
    let alpha = if allowed && count <= 0 { 0x60 } else { 0xff };
    if last_item_ticks > 0 && is_last_item {
        let gv = 255 - last_item_ticks * 15;
        (gv as u8, gv as u8, gv as u8, alpha)
    } else {
        (255, 255, 255, alpha)
    }
}

/// 标记进度条（`markerShare` 与 `markerType`）。
pub fn marker_quads(
    t: &mut Tesselator,
    x: f32,
    y: f32,
    share: f32,
    marker_type: i32,
) -> Vec<Vertex> {
    let y0 = y - 5.0;
    let y1 = y0 + 2.0;
    let mut out = fill(t, x, y0, x + 16.0, y1, 0xff60_6060u32 as i32);
    let color = if marker_type == 1 {
        0xff00_ff00u32 as i32
    } else {
        0xff47_6543u32 as i32
    };
    out.extend(fill(t, x, y0, x + share * 16.0, y1, color));
    out
}

/// 源 `drawScrollBar`：`alpha <= 0` 不画；颜色 `(alpha<<24)|0xaaaaaa`。
#[allow(clippy::too_many_arguments)]
pub fn draw_scroll_bar(
    t: &mut Tesselator,
    bbox_x: i32,
    bbox_w: i32,
    sb_x_unused: f32,
    sb_y: f32,
    sb_w: f32,
    sb_h: f32,
    alpha: f32,
) -> Vec<Vertex> {
    let _ = sb_x_unused;
    if alpha <= 0.0 {
        return Vec::new();
    }
    let color = (((255.0 * alpha) as i32) << 24) | 0x00aa_aaaa;
    let xx = (bbox_x + bbox_w) as f32;
    fill(t, xx - sb_w, sb_y, xx, sb_y + sb_h, color)
}

/// 源 `onSelect`：仅当允许且 `addItem` 成功才记闪烁；恒返回 false。
pub fn on_select(
    last_item_index: &mut i32,
    last_item_ticks: &mut i32,
    allowed: bool,
    add_item_ok: bool,
    grid_id: i32,
) -> bool {
    if allowed && add_item_ok {
        *last_item_index = grid_id;
        *last_item_ticks = 7;
    }
    false
}

/// 源计数文本位置：`k = 0.5*GuiScale`，`tx = floorAlign(k*(xf + border + 3))`。
pub fn count_text_pos(gs: &GuiScale, xf: f32, yf: f32, border: i32) -> (f32, f32) {
    let k = 0.5 * gs.scale;
    let b = border as f32;
    (
        gs.floor_align(k * (xf + b + 3.0)),
        gs.floor_align(k * (yf + b + 3.0)),
    )
}

fn fill(t: &mut Tesselator, x0: f32, y0: f32, x1: f32, y1: f32, c: i32) -> Vec<Vertex> {
    t.begin_quads();
    t.color_rgb_packed(c);
    t.vertex(x0, y0, 0.0);
    t.vertex(x0, y1, 0.0);
    t.vertex(x1, y1, 0.0);
    t.vertex(x1, y0, 0.0);
    t.end()
}
