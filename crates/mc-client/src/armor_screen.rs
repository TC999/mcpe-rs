//! 盔甲屏（源 `gui/screens/ArmorScreen.cpp` 的布局与物品搬运逻辑）。
//!
//! 对应 PORT-CLIENT-032：`setupPositions` 的面板/盔甲按钮/玩家预览几何，
//! `updateItems` 的盔甲槽筛选，以及 `addItem`/`takeAndClearSlot`/`canMoveToSlot` 的搬运决策。

pub const BORDER_PIXELS: f32 = 4.0;
pub const BLOCK_PIXELS: f32 = 24.0;
pub const ITEM_SIZE: i32 = 32;
pub const BX: i32 = 10;
pub const BY: i32 = 6;
/// 源 `Inventory::MAX_SELECTION_SIZE`（快捷栏 9 格）。
pub const MAX_SELECTION_SIZE: usize = 9;

/// 源 `IntRectangle`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IntRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// 物品的最小视图（`ItemInstance` + `ArmorItem`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemView {
    pub is_armor: bool,
    /// 源 `ArmorItem::slot`（0 头盔 … 3 靴子）；非盔甲无意义。
    pub armor_slot: i32,
    pub id: i32,
}

/// 盔甲屏的按钮动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmorClick {
    Close,
    /// 点击盔甲槽（0..3）→ 取下该槽装备。
    TakeSlot(usize),
    None,
}

/// 源 `ArmorScreen::setupPositions` 的几何结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmorLayout {
    pub pane: IntRect,
    pub armor_buttons: [IntRect; 4],
    pub player_bg: IntRect,
    pub gui_slot_size: (i32, i32),
    pub pane_frame_size: (i32, i32),
    pub background_size: (i32, i32),
}

/// 源 `setupPositions`（`ArmorScreen.cpp:108-152`）的几何部分。
pub fn setup_positions(width: i32, height: i32) -> ArmorLayout {
    let max_width = (width as f32 / 1.8) as i32 - BX - BX;
    let columns = max_width / ITEM_SIZE;
    let real_width = columns * ITEM_SIZE;
    let pane_width = real_width + BX + BX;
    let real_bx = (pane_width - real_width) / 2;

    let pane = IntRect {
        x: real_bx,
        y: 26 + BY,
        w: real_width,
        h: height - BY - BY - 28,
    };

    let mut armor_buttons = [IntRect::default(); 4];
    for (i, b) in armor_buttons.iter_mut().enumerate() {
        *b = IntRect {
            x: pane_width,
            y: pane.y + 24 * i as i32,
            w: 20,
            h: 20,
        };
    }

    let xx = armor_buttons[0].x + armor_buttons[0].w;
    let xw = width - xx;
    let player_bg = IntRect {
        x: xx + xw / 10,
        y: pane.y,
        w: xw - (xw / 10) * 2,
        h: pane.h,
    };

    ArmorLayout {
        pane,
        armor_buttons,
        player_bg,
        gui_slot_size: (20, 20),
        pane_frame_size: (pane.w + 2, pane.h + 2),
        background_size: (width, height),
    }
}

/// 源 `ArmorScreen` 的物品搬运状态。
#[derive(Debug, Clone, Default)]
pub struct ArmorState {
    pub inventory: Vec<Option<ItemView>>,
    pub armor: [Option<ItemView>; 4],
    /// 源 `armorItems`：可装备物品在背包中的下标列表。
    pub armor_items: Vec<usize>,
    pub dropped: Vec<ItemView>,
    pub do_recreate_pane: bool,
}

impl ArmorState {
    pub fn new(inventory: Vec<Option<ItemView>>) -> Self {
        let mut s = ArmorState {
            inventory,
            armor: [None; 4],
            armor_items: Vec::new(),
            dropped: Vec::new(),
            do_recreate_pane: false,
        };
        s.update_items();
        s
    }

    /// 源 `updateItems`：从 `MAX_SELECTION_SIZE` 起收集盔甲物品。
    pub fn update_items(&mut self) {
        self.armor_items.clear();
        for i in MAX_SELECTION_SIZE..self.inventory.len() {
            if let Some(item) = self.inventory[i] {
                if item.is_armor {
                    self.armor_items.push(i);
                }
            }
        }
    }

    fn first_empty(&self) -> Option<usize> {
        self.inventory.iter().position(|s| s.is_none())
    }

    fn num_empty(&self) -> usize {
        self.inventory.iter().filter(|s| s.is_none()).count()
    }

    /// 源 `addItem`（`ArmorScreen.cpp:211-238`）：装备并从背包移除；旧装备回背包或丢弃。
    pub fn add_item(&mut self, item_index: usize) -> bool {
        let Some(instance) = self.armor_items.get(item_index).copied() else {
            return false;
        };
        let Some(instance) = self.inventory[instance] else {
            return false;
        };
        if !instance.is_armor {
            return false;
        }
        let slot = instance.armor_slot as usize;
        if slot >= 4 {
            return false;
        }
        let old = self.armor[slot];

        self.armor[slot] = Some(instance);
        let inv_index = self.armor_items[item_index];
        self.inventory[inv_index] = None;

        if let Some(old_item) = old {
            if let Some(idx) = self.first_empty() {
                self.inventory[idx] = Some(old_item);
            } else {
                self.dropped.push(old_item);
            }
        }

        self.do_recreate_pane = true;
        true
    }

    /// 源 `canMoveToSlot`：必须是盔甲且槽位一致。
    pub fn can_move_to_slot(slot: i32, item: ItemView) -> bool {
        item.is_armor && item.armor_slot == slot
    }

    /// 源 `takeAndClearSlot`（`ArmorScreen.cpp:295-309`）。
    pub fn take_and_clear_slot(&mut self, slot: usize) {
        if slot >= 4 {
            return;
        }
        let Some(item) = self.armor[slot] else {
            return;
        };
        let old_empty = self.num_empty();
        match self.first_empty() {
            Some(idx) => self.inventory[idx] = Some(item),
            None => self.dropped.push(item),
        }
        self.armor[slot] = None;
        let new_empty = self.num_empty();
        self.do_recreate_pane = self.do_recreate_pane || new_empty != old_empty;
    }

    /// 源 `buttonClicked`（`:201-209`）。
    pub fn button_clicked(&mut self, id: i32) -> ArmorClick {
        if id == 4 {
            return ArmorClick::Close;
        }
        if (0..4).contains(&id) {
            self.take_and_clear_slot(id as usize);
            return ArmorClick::TakeSlot(id as usize);
        }
        ArmorClick::None
    }

    /// 源 `tick`：先 tick 面板，再在 `doRecreatePane` 时重建。
    pub fn tick(&mut self) {
        if self.do_recreate_pane {
            self.update_items();
            self.do_recreate_pane = false;
        }
    }
}
