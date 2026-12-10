//! 箱子屏（源 `gui/screens/ChestScreen.cpp` 的布局与搬运合并逻辑）。
//!
//! 对应 PORT-CLIENT-034：双面板布局、`handleAddItem` 的「按住比例取物 + 目标容器堆叠合并 + 部分消耗」，
//! 以及 `setupPane` 的物品清单与面板矩形。

pub const BORDER_PIXELS: f32 = 4.0;
pub const BLOCK_PIXELS: f32 = 24.0;
pub const ITEM_SIZE: i32 = 32;
pub const BX: i32 = 10;
pub const BY: i32 = 6;
pub const MIN_CHARGE_MS: i32 = 200;
pub const MAX_HOLD_MS: f32 = 500.0;
pub const MAX_SELECTION_SIZE: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IntRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// 源 `setupPane` 的两个面板矩形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestLayout {
    pub inventory_pane: IntRect,
    pub chest_pane: IntRect,
    pub panes_bbox: IntRect,
    pub header: IntRect,
    pub header_chest: IntRect,
    pub close: IntRect,
}

/// 源 `setupPositions` + `setupPane` 的布局（`width` 为屏幕宽）。
pub fn setup_layout(width: i32, height: i32) -> ChestLayout {
    let header = IntRect {
        x: 0,
        y: 0,
        w: width / 2,
        h: 26,
    };
    let header_chest = IntRect {
        x: header.x + header.w,
        y: 0,
        w: width / 2,
        h: 26,
    };
    let close = IntRect {
        x: width - 19,
        y: 0,
        w: 19,
        h: 19,
    };

    let max_width = width / 2 - BX / 2;
    let columns = max_width / ITEM_SIZE;
    let real_width = columns * ITEM_SIZE;
    let real_bx = (width / 2 - real_width) / 2;

    let inventory_pane = IntRect {
        x: real_bx,
        y: 24 + BY,
        w: real_width,
        h: height - BY - BY - 24,
    };

    let panes_bbox = inventory_pane;
    let chest_pane = IntRect {
        x: inventory_pane.x + width / 2,
        y: inventory_pane.y,
        w: inventory_pane.w,
        h: inventory_pane.h,
    };
    let panes_bbox = IntRect {
        x: panes_bbox.x,
        y: panes_bbox.y,
        w: panes_bbox.w + (chest_pane.x - panes_bbox.x),
        h: panes_bbox.h,
    };

    ChestLayout {
        inventory_pane,
        chest_pane,
        panes_bbox,
        header,
        header_chest,
        close,
    }
}

/// 源 `ItemInstance` 子集。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemView {
    pub id: i32,
    pub count: i32,
    pub max_stack: i32,
}

/// 源 `FillingContainer::add` 的堆叠合并（返回未能放入的数量）。
pub fn add_to_container(container: &mut [Option<ItemView>], item: ItemView) -> i32 {
    let mut remaining = item.count;
    // 先并入已有同类栈
    for slot in container.iter_mut() {
        if remaining <= 0 {
            break;
        }
        if let Some(existing) = slot {
            if existing.id == item.id && existing.count < existing.max_stack {
                let space = existing.max_stack - existing.count;
                let moved = space.min(remaining);
                existing.count += moved;
                remaining -= moved;
            }
        }
    }
    // 再放到空槽
    for slot in container.iter_mut() {
        if remaining <= 0 {
            break;
        }
        if slot.is_none() {
            let moved = item.max_stack.min(remaining);
            *slot = Some(ItemView {
                id: item.id,
                count: moved,
                max_stack: item.max_stack,
            });
            remaining -= moved;
        }
    }
    remaining
}

/// 源 `handleAddItem` 的搬运结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddResult {
    /// 源 `added = (takenItem.count != wantedCount)`。
    pub added: bool,
    /// 源物品被消耗后的剩余数量（0 表示清空槽位）。
    pub source_left: i32,
    /// 目标容器最终获得的数量。
    pub moved: i32,
}

/// 源 `handleAddItem`（`ChestScreen.cpp:307-378`）的纯逻辑。
/// `item` 为源槽位物品，`percent` 与 `held_ms` 来自长按进度。
pub fn handle_add_item(
    to: &mut [Option<ItemView>],
    item: Option<ItemView>,
    percent: i32,
    held_ms: i32,
) -> AddResult {
    let Some(src) = item else {
        return AddResult {
            added: false,
            source_left: 0,
            moved: 0,
        };
    };
    let mut wanted = src.count * percent / 100;
    if wanted == 0 || held_ms < MIN_CHARGE_MS {
        wanted = 1;
    }

    let taken = ItemView {
        id: src.id,
        count: wanted,
        max_stack: src.max_stack,
    };
    let left = add_to_container(to, taken);
    let moved = wanted - left;
    let added = moved != 0;
    AddResult {
        added,
        source_left: src.count - moved,
        moved,
    }
}
