//! 创造模式方块选择屏（源 client/gui/screens/IngameBlockSelectionScreen.cpp）。
//!
//! # 范围
//!
//! 完整复刻源屏的**布局与交互**：
//!
//! - `init`：列数（创造 13 / 生存 9）、行数、内容尺寸、选中项回溯（:33-67）
//! - `renderSlots`：每行 182×22 的 gui.png 底板 + 选中框（:74-127）
//! - `getSlotPosX/Y` 与 `getSlotHeight`（:129-137、:312-314）
//! - `getSelectedSlot` 的命中换算（:205-219）
//! - `mouseClicked/mouseReleased` 的「点同格确认 / 点外面退出」（:221-254）
//! - `keyPressed` 的方向键移动与确认/取消（:164-203）
//! - `selectSlotAndClose`：moveToSelectionSlot(0) + selectSlot(0) + flashSlot（:256-267）
//!
//! 源的 `renderSlot` 里 3D 方块图标（`renderGuiItemCorrect`）依赖 TileRenderer 的
//! 世界内渲染，属渲染卡；这里给出槽位的**图标图集位置**与数量文字顶点。

use mc_render::tesselator::{Tesselator, Vertex};

use crate::font::Font;
use crate::hud::render_slot_text;
use crate::item_icon::{get_atlas_pos, icon_uv};
use crate::textures::blit_uv;

/// 源 `Inventory::MAX_SELECTION_SIZE`（Inventory.h:20）。
pub const MAX_SELECTION_SIZE: i32 = 9;

/// 源 `IngameBlockSelectionScreen` 的布局状态（:22-67）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockSelectionLayout {
    /// 源 `InventoryCols`：创造 13、生存 9（:36）。
    pub cols: i32,
    /// 源 `InventoryRows`（:38）。
    pub rows: i32,
    /// 源 `InventorySize` = 容器大小 - 9（:37）。
    pub size: i32,
    /// 源 `width` / `height`（屏宽高，GUI 坐标）。
    pub width: i32,
    pub height: i32,
    /// 源 `selectedItem`。
    pub selected_item: i32,
}

impl BlockSelectionLayout {
    /// 源 `init`（:33-67）的布局计算部分。
    ///
    /// `container_size` 是源 `inventory->getContainerSize()`（36 + 9 = 45）。
    pub fn new(creative: bool, container_size: i32, width: i32, height: i32) -> Self {
        let cols = if creative { 13 } else { 9 };
        let size = container_size - MAX_SELECTION_SIZE;
        let rows = 1 + (size - 1) / cols;
        BlockSelectionLayout {
            cols,
            rows,
            size,
            width,
            height,
            selected_item: 0,
        }
    }

    /// 源 `getSlotPosX`（:129-131）。
    pub fn slot_pos_x(&self, slot_x: i32) -> i32 {
        self.width / 2 - self.cols * 10 + slot_x * 20 + 2
    }

    /// 源 `getSlotPosY`（:133-137）：`yy = cols==9 ? 8 : 3`。
    pub fn slot_pos_y(&self, slot_y: i32) -> i32 {
        let yy = if self.cols == 9 { 8 } else { 3 };
        yy + slot_y * self.slot_height()
    }

    /// 源 `getSlotHeight`（:312-314）：9 列 22、13 列 20。
    pub fn slot_height(&self) -> i32 {
        if self.cols == 9 {
            22
        } else {
            20
        }
    }

    /// 源 `isAllowed`（:301-310）：非 demo 构建下即 0..size。
    pub fn is_allowed(&self, slot: i32) -> bool {
        slot >= 0 && slot < self.size
    }

    /// 源 `getSelectedSlot`（:205-219）：屏幕坐标 → 面板内槽位下标。
    pub fn selected_slot_at(&self, x: i32, y: i32) -> i32 {
        let left = self.width / 2 - self.cols * 10;
        let top = -4 + self.slot_pos_y(0);
        if x >= left && y >= top {
            let x_slot = (x - left) / 20;
            if x_slot < self.cols {
                let row = (y - top) / self.slot_height();
                return row * self.cols + x_slot;
            }
        }
        -1
    }

    /// 源 `_area`（:40-43）：`RectangleArea(getSlotPosX(0)-4, getSlotPosY(0)-4,
    /// getSlotPosX(cols)+4, getSlotPosY(rows)+4)`。
    pub fn area(&self) -> (f32, f32, f32, f32) {
        (
            (self.slot_pos_x(0) - 4) as f32,
            (self.slot_pos_y(0) - 4) as f32,
            (self.slot_pos_x(self.cols) + 4) as f32,
            (self.slot_pos_y(self.rows) + 4) as f32,
        )
    }

    /// 点是否落在 `_area` 内（源 `RectangleArea::isInside`）。
    pub fn area_contains(&self, x: f32, y: f32) -> bool {
        let (x0, y0, x1, y1) = self.area();
        x >= x0 && x < x1 && y >= y0 && y < y1
    }

    /// 源 `init` 的选中项回溯（:45-59）：从选择区之后找与当前选中相同的槽。
    ///
    /// 源的行为：`selected` 为空/无效时**直接置 0 并 return**；有值但循环没找到时
    /// `selectedItem` **保持原值**（源未重置）。这里逐行对应。
    pub fn resolve_selected(&mut self, items: &[Option<i32>], selected_item_id: Option<i32>) {
        let Some(id) = selected_item_id else {
            self.selected_item = 0;
            return;
        };
        for i in MAX_SELECTION_SIZE..self.size {
            if items.get(i as usize).copied().flatten() == Some(id) {
                self.selected_item = i - MAX_SELECTION_SIZE;
                break;
            }
        }
        if !self.is_allowed(self.selected_item) {
            self.selected_item = 0;
        }
    }

    /// 源 `keyPressed`（:164-203）的选中项移动。
    ///
    /// 返回是否移动了选中项。`key` 为源 Keyboard 的键码（LEFT/RIGHT/UP/DOWN）。
    pub fn key_move(&mut self, key: i32) -> bool {
        let sel_x = self.selected_item % self.cols;
        let sel_y = self.selected_item / self.cols;
        let mut tmp = self.selected_item;
        match key {
            37 if sel_x > 0 => tmp -= 1,                     // LEFT
            39 if sel_x < self.cols - 1 => tmp += 1,         // RIGHT
            40 if sel_y < self.rows - 1 => tmp += self.cols, // DOWN
            38 if sel_y > 0 => tmp -= self.cols,             // UP
            _ => {}
        }
        if self.is_allowed(tmp) {
            self.selected_item = tmp;
            return tmp != self.selected_item;
        }
        false
    }

    /// 源 `keyPressed` 的确认键（源 `options.keyMenuOk`，桌面为回车）。
    pub fn is_confirm_key(key: i32) -> bool {
        key == 13
    }

    /// 源 `keyPressed` 的取消键（源 `options.keyMenuCancel`，桌面为 ESC）。
    pub fn is_cancel_key(key: i32) -> bool {
        key == 27
    }
}

/// 源 `selectSlotAndClose` 的背包操作（:256-267）。
///
/// 返回要执行的步骤：`move_to_selection_slot(0, selected+9, true)` → `select_slot(0)`。
pub fn select_and_close(layout: &BlockSelectionLayout) -> (i32, i32) {
    (0, layout.selected_item + MAX_SELECTION_SIZE)
}

/// 源 `mouseReleased` 的判定（:239-254）。
///
/// 返回：`Some(true)` = 确认并关闭；`Some(false)` = 取消并关闭；`None` = 无动作。
pub fn mouse_released(
    layout: &BlockSelectionLayout,
    pending_quit: bool,
    x: i32,
    y: i32,
) -> Option<bool> {
    let slot = layout.selected_slot_at(x, y);
    if layout.is_allowed(slot) && slot == layout.selected_item {
        return Some(true);
    }
    if pending_quit && !layout.area_contains(x as f32, y as f32) {
        return Some(false);
    }
    None
}

/// 源 `mouseClicked` 的判定（:221-237）。
///
/// 返回：`Some(selected)` = 选中项被改变；`None` = 未命中（此时 `_pendingQuit` 由调用方置位）。
pub fn mouse_clicked(layout: &mut BlockSelectionLayout, x: i32, y: i32) -> Option<i32> {
    let slot = layout.selected_slot_at(x, y);
    if layout.is_allowed(slot) {
        layout.selected_item = slot;
        Some(slot)
    } else {
        None
    }
}

/// 源 `renderSlots`（:74-127）的底板与选中框顶点。
///
/// 源每行画：9 列 → `blit(x, y, 0, 0, 182, 22)`；13 列 →
/// `blit(x, y, 0, 0, 162, 22)` + `blit(x+162, y, 102, 0, 100, 22)`（:95-104）。
pub fn render_slots_geometry(layout: &BlockSelectionLayout) -> Vec<Vertex> {
    let mut t = Tesselator::new();
    let mut out = Vec::new();
    let z = -90.0f32;
    let mut quad = |t: &mut Tesselator, x: f32, y: f32, sx: i32, sy: i32, w: f32, h: f32| {
        let uv = blit_uv(sx, sy, w as i32, h as i32);
        t.begin_quads();
        t.color_abgr(0xffff_ffff);
        t.vertex_uv(x, y + h, z, uv[0], uv[3]);
        t.vertex_uv(x + w, y + h, z, uv[2], uv[3]);
        t.vertex_uv(x + w, y, z, uv[2], uv[1]);
        t.vertex_uv(x, y, z, uv[0], uv[1]);
        out.extend(t.end());
    };
    for r in 0..layout.rows {
        let x = (layout.slot_pos_x(0) - 3) as f32;
        let y = (layout.slot_pos_y(r) - 3) as f32;
        if layout.cols == 9 {
            quad(&mut t, x, y, 0, 0, 182.0, 22.0);
        } else {
            quad(&mut t, x, y, 0, 0, 162.0, 22.0);
            quad(&mut t, x + 162.0, y, 102, 0, 100.0, 22.0);
        }
    }
    if layout.selected_item >= 0 {
        let x = (layout.slot_pos_x(layout.selected_item % layout.cols) - 4) as f32;
        let y = (layout.slot_pos_y(layout.selected_item / layout.cols) - 4) as f32;
        quad(&mut t, x, y, 0, 22, 24.0, 22.0);
    }
    out
}

/// 源 `renderSlot`（:147-162）的图标 UV（`ItemRenderer::renderGuiItem` 的图集位置）。
///
/// 返回 None 表示该物品没有图集图标（源走 3D 方块渲染分支）。
pub fn slot_icon_uv(id: i32, aux: i32) -> Option<[f32; 4]> {
    let i = get_atlas_pos(id, aux);
    if i < 0 {
        return None;
    }
    Some(icon_uv(i))
}

/// 源 `renderSlot` 的数量文字（:157-161）：非创造模式且槽位合法时才画。
#[allow(clippy::too_many_arguments)]
pub fn slot_count_text(
    font: &Font,
    t: &mut Tesselator,
    layout: &BlockSelectionLayout,
    creative: bool,
    slot: i32,
    count: i32,
    x: i32,
    y: i32,
    inv_gui_scale: f32,
    gui_scale: f32,
) -> Option<Vec<Vertex>> {
    if creative {
        return None;
    }
    if !layout.is_allowed(slot - MAX_SELECTION_SIZE) {
        return None;
    }
    let k = 0.5 * gui_scale;
    render_slot_text(
        font,
        t,
        count,
        true,
        k * (x as f32 * inv_gui_scale + inv_gui_scale),
        k * y as f32,
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creative_uses_13_columns_and_20px_rows() {
        let l = BlockSelectionLayout::new(true, 45, 480, 320);
        assert_eq!(l.cols, 13);
        assert_eq!(l.size, 36);
        assert_eq!(l.rows, 1 + 35 / 13);
        assert_eq!(l.slot_height(), 20);
        assert_eq!(l.slot_pos_y(0), 3);
    }

    #[test]
    fn survival_uses_9_columns_and_22px_rows() {
        let l = BlockSelectionLayout::new(false, 45, 480, 320);
        assert_eq!(l.cols, 9);
        assert_eq!(l.rows, 4);
        assert_eq!(l.slot_height(), 22);
        assert_eq!(l.slot_pos_y(0), 8);
        assert_eq!(l.slot_pos_x(0), 480 / 2 - 90 + 2);
    }

    #[test]
    fn selected_slot_hit_test_matches_source() {
        let l = BlockSelectionLayout::new(false, 45, 480, 320);
        let left = 480 / 2 - 90;
        let top = -4 + 8;
        assert_eq!(l.selected_slot_at(left, top), 0);
        assert_eq!(l.selected_slot_at(left + 20, top), 1);
        assert_eq!(l.selected_slot_at(left, top + 22), 9);
        assert_eq!(l.selected_slot_at(left - 1, top), -1);
        assert_eq!(l.selected_slot_at(left + 9 * 20, top), -1);
    }

    #[test]
    fn is_allowed_covers_zero_to_size() {
        let l = BlockSelectionLayout::new(false, 45, 480, 320);
        assert!(l.is_allowed(0));
        assert!(l.is_allowed(l.size - 1));
        assert!(!l.is_allowed(l.size));
        assert!(!l.is_allowed(-1));
    }

    #[test]
    fn key_move_stops_at_edges() {
        let mut l = BlockSelectionLayout::new(false, 45, 480, 320);
        l.selected_item = 0;
        l.key_move(37); // LEFT 在首列无效
        assert_eq!(l.selected_item, 0);
        l.key_move(39);
        assert_eq!(l.selected_item, 1);
        l.key_move(40);
        assert_eq!(l.selected_item, 10);
        l.key_move(38);
        assert_eq!(l.selected_item, 1);
    }

    #[test]
    fn select_and_close_moves_into_first_selection_slot() {
        let mut l = BlockSelectionLayout::new(false, 45, 480, 320);
        l.selected_item = 5;
        assert_eq!(select_and_close(&l), (0, 14));
    }

    #[test]
    fn mouse_click_selects_and_release_confirms() {
        let mut l = BlockSelectionLayout::new(false, 45, 480, 320);
        let left = 480 / 2 - 90;
        let top = -4 + 8;
        assert_eq!(mouse_clicked(&mut l, left + 40, top), Some(2));
        assert_eq!(l.selected_item, 2);
        assert_eq!(mouse_released(&l, false, left + 40, top), Some(true));
        // 点面板外且 pending_quit → 取消
        assert_eq!(mouse_released(&l, true, 0, 0), Some(false));
        // 点面板内其它格 → 无动作
        assert_eq!(mouse_released(&l, true, left, top), None);
    }

    #[test]
    fn area_covers_whole_grid_plus_margin() {
        let l = BlockSelectionLayout::new(false, 45, 480, 320);
        let (x0, y0, x1, y1) = l.area();
        assert!(x0 < l.slot_pos_x(0) as f32);
        assert!(y0 < l.slot_pos_y(0) as f32);
        assert!(x1 > l.slot_pos_x(l.cols - 1) as f32);
        assert!(y1 > l.slot_pos_y(l.rows - 1) as f32);
        assert!(l.area_contains(x0 + 1.0, y0 + 1.0));
        assert!(!l.area_contains(x0 - 1.0, y0));
    }

    #[test]
    fn resolve_selected_finds_matching_item() {
        let mut l = BlockSelectionLayout::new(false, 45, 480, 320);
        let mut items = vec![None; 45];
        items[12] = Some(4);
        l.resolve_selected(&items, Some(4));
        assert_eq!(l.selected_item, 12 - MAX_SELECTION_SIZE);
        // 找不到 → 保持原值（源不重置，Gui 侧只做 isAllowed 兜底）
        l.resolve_selected(&items, Some(99));
        assert_eq!(l.selected_item, 3);
        // 选中为空 → 直接置 0
        l.resolve_selected(&items, None);
        assert_eq!(l.selected_item, 0);
    }

    #[test]
    fn render_slots_emits_one_quad_per_row_plus_selection() {
        let l = BlockSelectionLayout::new(false, 45, 480, 320);
        let verts = render_slots_geometry(&l);
        // 4 行 + 1 个选中框 = 5 quad = 30 顶点
        assert_eq!(verts.len(), (l.rows as usize + 1) * 6);
    }
}
