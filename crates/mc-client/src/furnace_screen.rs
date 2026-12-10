//! 熔炉屏（源 `gui/screens/FurnaceScreen.cpp` 的布局与槽位规则）。
//!
//! 对应 PORT-CLIENT-033：`setupPositions` 的三槽位几何、`isAllowed` 的燃料/原料判定、
//! `canMoveToFurnace` 的堆叠规则、`updateItems` 的燃料/原料去重，以及槽位选中/取下。

pub const BORDER_PIXELS: f32 = 4.0;
pub const BLOCK_PIXELS: f32 = 24.0;
pub const ITEM_SIZE: i32 = 32;
pub const BX: i32 = 10;
pub const BY: i32 = 6;

/// 源 `FurnaceTileEntity::SLOT_*`。
pub const SLOT_INGREDIENT: i32 = 0;
pub const SLOT_FUEL: i32 = 1;
pub const SLOT_RESULT: i32 = 2;

/// 源 `Inventory::MAX_SELECTION_SIZE`。
pub const MAX_SELECTION_SIZE: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IntRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// 槽位按钮（源 `btnIngredient`/`btnFuel`/`btnResult` + `btnClose`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FurnaceButton {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// 源 `setupPositions` 的几何结果（槽位尺寸由 NinePatch 决定，作为输入）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FurnaceLayout {
    pub pane: IntRect,
    pub ingredient: FurnaceButton,
    pub fuel: FurnaceButton,
    pub result: FurnaceButton,
    pub close: FurnaceButton,
    pub desc_width: f32,
    pub slot_marker_size: (i32, i32),
}

/// 源 `setupPositions`（`FurnaceScreen.cpp:129-179`）。`slot_w/h` 为 `guiSlot` 的尺寸。
pub fn setup_positions(width: i32, height: i32, slot_w: i32, slot_h: i32) -> FurnaceLayout {
    let max_width = width / 2 - BX - BX;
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

    let cx = pane.x + pane.w;
    let right_width = width - cx;
    let space = right_width - (2 * slot_w + 40);
    let margin = space / 2;
    let bx0 = cx + margin;
    let bx1 = width - margin - slot_w;

    let by = 36;
    let ingredient = FurnaceButton {
        id: SLOT_INGREDIENT,
        x: bx0,
        y: by,
        w: slot_w,
        h: slot_h,
    };
    let fuel = FurnaceButton {
        id: SLOT_FUEL,
        x: bx0,
        y: by + 20 + slot_h,
        w: slot_w,
        h: slot_h,
    };
    let result = FurnaceButton {
        id: SLOT_RESULT,
        x: bx1,
        y: (ingredient.y + fuel.y) / 2,
        w: slot_w,
        h: slot_h,
    };

    FurnaceLayout {
        pane,
        ingredient,
        fuel,
        result,
        close: FurnaceButton {
            id: 5,
            x: width - 19,
            y: 0,
            w: 19,
            h: 19,
        },
        desc_width: 90.0f32.min((width - bx1 + 24 - 4) as f32),
        slot_marker_size: (slot_w + 4, slot_h + 4),
    }
}

/// 物品（源 `ItemInstance` 子集）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemView {
    pub id: i32,
    pub count: i32,
    pub max_stack: i32,
    /// 源 `FurnaceTileEntity::getBurnDuration(item) > 0`。
    pub is_fuel: bool,
    /// 源 `FurnaceRecipes::getInstance()->getResult(item.id)` 是否非空。
    pub has_recipe: bool,
}

impl ItemView {
    fn matches(&self, other: &ItemView) -> bool {
        self.id == other.id
    }
    fn is_stackable(&self, other: &ItemView) -> bool {
        self.id == other.id
    }
}

/// 源 `FurnaceScreen` 的槽位规则状态。
#[derive(Debug, Clone, Default)]
pub struct FurnaceState {
    /// 源 `inventoryItems`（可搬运物品）。
    pub inventory_items: Vec<ItemView>,
    /// 源 `inventorySlots`（对应的背包槽位）。
    pub inventory_slots: Vec<usize>,
    /// 源 `selectedSlot`：0=原料、1=燃料；-1 未选。
    pub selected_slot: i32,
    /// 源 `furnace->getItem(selectedSlot)`。
    pub furnace_slot: Option<ItemView>,
    pub do_recreate_pane: bool,
}

impl FurnaceState {
    /// 源 `updateItems`（`:398-427`）：先燃料后原料，按 id 匹配去重。
    pub fn update_items(
        &mut self,
        inventory: &[Option<ItemView>],
        fuel_list: &[ItemView],
        ingredient_list: &[ItemView],
    ) {
        self.inventory_items.clear();
        self.inventory_slots.clear();
        for (i, slot) in inventory.iter().enumerate().skip(MAX_SELECTION_SIZE) {
            let Some(item) = *slot else { continue };
            if fuel_list.iter().any(|f| item.matches(f)) {
                self.inventory_slots.push(i);
                self.inventory_items.push(item);
                continue;
            }
            if ingredient_list.iter().any(|g| item.matches(g)) {
                self.inventory_slots.push(i);
                self.inventory_items.push(item);
            }
        }
    }

    /// 源 `isAllowed`（`:366-378`）：燃料槽看 burn duration，原料槽看是否有配方结果。
    pub fn is_allowed(&self, slot: usize) -> bool {
        if slot >= self.inventory_items.len() {
            return false;
        }
        let item = self.inventory_items[slot];
        if self.selected_slot == SLOT_FUEL {
            item.is_fuel
        } else if self.selected_slot == SLOT_INGREDIENT {
            item.has_recipe
        } else {
            false
        }
    }

    /// 源 `canMoveToFurnace`（`:429-437`）。
    pub fn can_move_to_furnace(&self, inventory_slot: usize) -> bool {
        if !self.is_allowed(inventory_slot) {
            return false;
        }
        let Some(jitem) = self.furnace_slot else {
            return true;
        };
        let item = self.inventory_items[inventory_slot];
        item.is_stackable(&jitem) && jitem.count < jitem.max_stack
    }

    /// 源 `buttonClicked`（`:273-291`）：结果槽不可选中；再次点击同一槽位则取下。
    pub fn button_clicked(&mut self, id: i32) -> bool {
        if !(SLOT_INGREDIENT..=SLOT_RESULT).contains(&id) {
            return false;
        }
        let old_slot = self.selected_slot;
        if id != SLOT_RESULT {
            self.selected_slot = id;
        }
        if old_slot == self.selected_slot {
            // 取下该槽位（本卡只返回是否触发取下）
            return true;
        }
        false
    }
}
