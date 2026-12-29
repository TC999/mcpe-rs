//! 物品栏完整交互（源 Gui.cpp:129-232 + 424-471 的点击/按键/丢弃）。
//!
//! # 范围
//!
//! 源 `Gui` 承担了「快捷栏」这一层物品栏交互：
//!
//! - `getSlotIdAt`：屏幕坐标 → 快捷栏槽位（`Gui.cpp:129-145`）
//! - `handleClick`：点击选槽；最后一格进方块选择屏（`:181-197`）
//! - `handleKeyPressed`：`c`/`4` 前后选槽、`d` 打开方块选择屏（`:199-219`）
//! - `tickItemDrop`：长按丢出物品（`:447-471`）
//! - `flashSlot`：选槽高亮闪烁（`:155-158`、`:737-746`）
//!
//! 与 `hud.rs`（纯几何）不同，本模块持有**可变状态**并直接操作背包。

use mc_world::inventory::Inventory;

use crate::hud::HudLayout;

/// 源 `Gui::DropTicks`（Gui.cpp:26）。
pub const DROP_TICKS: f32 = 40.0;

/// 源 `Gui::handleClick` 的动作结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    /// 选中的槽位变了（源 `inventory->selectSlot(slot)`）。
    SelectSlot(i32),
    /// 点中了最后一格 → 源 `screenChooser.setScreen(SCREEN_BLOCKSELECTION)`。
    OpenBlockSelection,
    /// 没点中快捷栏。
    None,
}

/// 源 `Gui` 中与物品栏交互相关的状态（Gui.h:89-119 的子集）。
#[derive(Debug, Clone)]
pub struct InventoryUi {
    pub layout: HudLayout,
    /// 源 `_flashSlotId`。
    pub flash_slot_id: i32,
    /// 源 `_flashSlotStartTime`（秒）。
    pub flash_slot_start_time: f32,
    /// 源 `_currentDropTicks`。
    pub current_drop_ticks: f32,
    /// 源 `_currentDropSlot`。
    pub current_drop_slot: i32,
    /// 源 `itemNameOverlayTime`。
    pub item_name_overlay_time: f32,
    /// 源 `tickCount`。
    pub tick_count: i32,
    /// 源 `_numSlots`（触摸屏可少于 9）。
    pub num_slots: i32,
}

impl Default for InventoryUi {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryUi {
    /// 源构造（Gui.cpp:30-51）：`_numSlots = 4`，其余初值见字段。
    pub fn new() -> Self {
        InventoryUi {
            layout: HudLayout::default(),
            flash_slot_id: -1,
            flash_slot_start_time: -1.0,
            current_drop_ticks: -1.0,
            current_drop_slot: -1,
            item_name_overlay_time: 2.0,
            tick_count: 0,
            num_slots: 9,
        }
    }

    /// 源 `getNumSlots`（:151-153）。
    pub fn num_slots(&self) -> i32 {
        self.num_slots
    }

    /// 源 `getSlotIdAt`（:129-145）。
    pub fn slot_id_at(&self, x: i32, y: i32) -> i32 {
        let mut layout = self.layout;
        layout.num_slots = self.num_slots;
        layout.get_slot_id_at(x, y)
    }

    /// 源 `isInside`（:147-149）。
    pub fn is_inside(&self, x: i32, y: i32) -> bool {
        self.slot_id_at(x, y) != -1
    }

    /// 源 `flashSlot`（:155-158）。
    pub fn flash_slot(&mut self, slot: i32, now_seconds: f32) {
        self.flash_slot_id = slot;
        self.flash_slot_start_time = now_seconds;
    }

    /// 源 `handleClick`（:181-197）：只有左键生效。
    pub fn handle_click(
        &mut self,
        button: i32,
        x: i32,
        y: i32,
        inv: &mut Inventory,
    ) -> ClickAction {
        if button != 0 {
            return ClickAction::None;
        }
        let slot = self.slot_id_at(x, y);
        if slot == -1 {
            return ClickAction::None;
        }
        if slot == self.num_slots - 1 {
            return ClickAction::OpenBlockSelection;
        }
        inv.select_slot(slot);
        self.item_name_overlay_time = 0.0;
        ClickAction::SelectSlot(slot)
    }

    /// 源 `handleKeyPressed`（:199-219）。
    ///
    /// 源键码：`99` = `c`、`4` = 数字 4、`100` = `d`。
    pub fn handle_key(&mut self, key: i32, inv: &mut Inventory) -> ClickAction {
        if key == 99 {
            if inv.selected > 0 {
                inv.selected -= 1;
                return ClickAction::SelectSlot(inv.selected);
            }
        } else if key == 4 {
            if inv.selected < self.num_slots - 2 {
                inv.selected += 1;
                return ClickAction::SelectSlot(inv.selected);
            }
        } else if key == 100 {
            return ClickAction::OpenBlockSelection;
        }
        ClickAction::None
    }

    /// 源 `tick` 中与物品栏相关的部分（:221-232）。
    pub fn tick(
        &mut self,
        creative: bool,
        left_mouse_down: bool,
        mouse_x: i32,
        mouse_y: i32,
    ) -> Option<i32> {
        self.tick_count += 1;
        if self.item_name_overlay_time < 2.0 {
            self.item_name_overlay_time += 1.0 / mc_core::consts::TICKS_PER_SECOND as f32;
        }
        if !creative {
            self.tick_item_drop(left_mouse_down, mouse_x, mouse_y)
        } else {
            None
        }
    }

    /// 源 `tickItemDrop`（:447-471）：长按同一槽 40 tick 丢出一个。
    ///
    /// 返回被丢出的槽位（`Some(slot)` 表示本 tick 触发丢弃）。
    pub fn tick_item_drop(
        &mut self,
        left_mouse_down: bool,
        mouse_x: i32,
        mouse_y: i32,
    ) -> Option<i32> {
        let mut active = false;
        let mut dropped: Option<i32> = None;
        if left_mouse_down {
            let slot = self.slot_id_at(mouse_x, mouse_y);
            if slot >= 0 && slot < self.num_slots - 1 {
                if slot != self.current_drop_slot {
                    self.current_drop_ticks = 0.0;
                    self.current_drop_slot = slot;
                }
                active = true;
                self.current_drop_ticks += 1.0;
                if self.current_drop_ticks >= DROP_TICKS {
                    // 源在达到 DropTicks 时把 isCurrentlyActive 置 false 并丢出
                    dropped = Some(slot);
                    active = false;
                }
            }
        }
        if !active {
            self.current_drop_slot = -1;
            self.current_drop_ticks = -1.0;
        }
        dropped
    }

    /// 源 `renderToolBar` 的丢弃进度条高度（:726）：`17 * (_currentDropTicks + a) / DropTicks`。
    pub fn drop_bar_height(&self, a: f32) -> i32 {
        (17.0 * (self.current_drop_ticks + a) / DROP_TICKS) as i32
    }

    /// 源 `renderToolBar` 的闪烁槽颜色（:742）。
    ///
    /// `since > 0.2` 时源把 `_flashSlotId` 置 -1 并**不再画**；返回 None。
    pub fn flash_color(&mut self, now_seconds: f32) -> Option<(i32, i32)> {
        if self.flash_slot_id < 0 {
            return None;
        }
        let since = now_seconds - self.flash_slot_start_time;
        if since > 0.2 {
            self.flash_slot_id = -1;
            return None;
        }
        let x = self.layout.mc_width / 2 - self.num_slots * 10 + self.flash_slot_id * 20 + 2;
        // 源 Gui.cpp:742 的 6.28f 是 2π 的近似字面量，保持原值
        #[allow(clippy::approx_constant)]
        let pulse = (0x51 as f32 - 0x50 as f32 * mc_core::mth::cos(10.0 * 6.28 * since)) as i32;
        let color = 0x00ff_ffffi32.wrapping_add(pulse << 24);
        Some((x, color))
    }

    /// 源 `getSlotPos`（:160-165）。
    pub fn slot_pos(&self, slot: i32) -> (i32, i32) {
        let mut layout = self.layout;
        layout.num_slots = self.num_slots;
        layout.get_slot_pos(slot)
    }

    /// 源 `getRectangleArea`（:167-179）。
    pub fn rectangle_area(&self, extend_side: i32) -> (f32, f32, f32, f32) {
        let mut layout = self.layout;
        layout.num_slots = self.num_slots;
        layout.get_rectangle_area(extend_side)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv() -> Inventory {
        Inventory::new(false)
    }

    /// 快捷栏槽位中心 → 物理像素。
    ///
    /// 源 `getSlotIdAt` 先把物理坐标乘 `InvGuiScale` 再与 `xBase = 2 + sw/2 - n*10`
    /// 比较，且 y 只接受 `[sh-19, sh]`（`slot_pos` 给出的 y 是 `sh-22`，顶部 3px
    /// 不命中——源行为如此）。这里按同一公式反算槽位中心。
    fn physical(ui: &InventoryUi, slot: i32) -> (i32, i32) {
        let inv = ui.layout.inv_gui_scale;
        let sw = (ui.layout.mc_width as f32 * inv) as i32;
        let sh = (ui.layout.mc_height as f32 * inv) as i32;
        let x_base = 2 + sw / 2 - ui.num_slots * 10;
        let gx = x_base + slot * 20 + 10;
        let gy = sh - 8;
        ((gx as f32 / inv) as i32, (gy as f32 / inv) as i32)
    }

    #[test]
    fn click_selects_slot_and_opens_block_selection_on_last() {
        let mut ui = InventoryUi::new();
        let mut inv = inv();
        let (x3, y3) = physical(&ui, 3);
        assert_eq!(
            ui.handle_click(0, x3, y3, &mut inv),
            ClickAction::SelectSlot(3)
        );
        assert_eq!(inv.selected, 3);
        assert_eq!(ui.item_name_overlay_time, 0.0);
        let (x8, y8) = physical(&ui, 8);
        assert_eq!(
            ui.handle_click(0, x8, y8, &mut inv),
            ClickAction::OpenBlockSelection
        );
        // 右键无效
        assert_eq!(ui.handle_click(1, x3, y3, &mut inv), ClickAction::None);
    }

    #[test]
    fn key_pressed_moves_selection_within_bounds() {
        let mut ui = InventoryUi::new();
        let mut inv = inv();
        inv.selected = 0;
        // c：只有 >0 才减
        assert_eq!(ui.handle_key(99, &mut inv), ClickAction::None);
        inv.selected = 2;
        assert_eq!(ui.handle_key(99, &mut inv), ClickAction::SelectSlot(1));
        // 4：只有 < numSlots-2 才加
        inv.selected = 6;
        assert_eq!(ui.handle_key(4, &mut inv), ClickAction::SelectSlot(7));
        assert_eq!(ui.handle_key(4, &mut inv), ClickAction::None);
        // d：打开方块选择屏
        assert_eq!(
            ui.handle_key(100, &mut inv),
            ClickAction::OpenBlockSelection
        );
    }

    #[test]
    fn tick_item_drop_needs_40_ticks_on_same_slot() {
        let mut ui = InventoryUi::new();
        let (x, y) = physical(&ui, 2);
        for _ in 0..39 {
            assert!(ui.tick_item_drop(true, x, y).is_none(), "前 39 tick 不丢弃");
        }
        assert_eq!(ui.tick_item_drop(true, x, y), Some(2), "第 40 tick 丢出");
        // 松开 → 归零
        ui.tick_item_drop(false, x, y);
        assert_eq!(ui.current_drop_slot, -1);
        assert_eq!(ui.current_drop_ticks, -1.0);
    }

    #[test]
    fn tick_item_drop_ignores_last_slot_and_outside() {
        let mut ui = InventoryUi::new();
        let (x8, y8) = physical(&ui, 8);
        for _ in 0..60 {
            assert!(ui.tick_item_drop(true, x8, y8).is_none(), "最后一格不丢弃");
            assert!(ui.tick_item_drop(true, 0, 0).is_none(), "面板外不丢弃");
        }
    }

    #[test]
    fn flash_color_expires_after_200ms() {
        let mut ui = InventoryUi::new();
        ui.flash_slot(4, 100.0);
        assert!(ui.flash_color(100.05).is_some());
        assert!(ui.flash_color(100.25).is_none());
        assert_eq!(ui.flash_slot_id, -1);
    }

    #[test]
    fn drop_bar_height_scales_with_progress() {
        let mut ui = InventoryUi::new();
        ui.current_drop_ticks = 0.0;
        assert_eq!(ui.drop_bar_height(0.0), 0);
        ui.current_drop_ticks = DROP_TICKS;
        assert_eq!(ui.drop_bar_height(0.0), 17);
    }
}
