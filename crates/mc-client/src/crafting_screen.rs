//! 合成屏（源 `gui/screens/crafting/PaneCraftingScreen.cpp` 的布局与配方可造性）。
//!
//! 对应 PORT-CLIENT-037：分类按钮/合成按钮/滚动面板的布局、结果名的排序前缀、
//! 分类位掩码归属，以及 `recheckRecipes` 的「材料需求 / 库存统计 / 可否合成」。

use crate::item_pack::{is_any_aux_value, ItemPack, ANY_AUX_VALUE};

pub const BORDER_PIXELS: f32 = 4.0;
pub const DESC_FRAME_WIDTH: i32 = 100;
/// 源 `Tile::cloth()->id`。
pub const TILE_CLOTH: i32 = 35;
/// 源 `Item::dye_powder()->id`（DyePowderItem(95) → 95+256）。
pub const ITEM_DYE_POWDER: i32 = 351;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IntRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// 源 `setupPositions` 的几何结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftLayout {
    pub button_height: i32,
    pub category_buttons: Vec<IntRect>,
    pub craft: IntRect,
    pub close: IntRect,
    pub pane: IntRect,
    pub pane_frame_size: (i32, i32),
}

/// 源 `setupPositions`（`PaneCraftingScreen.cpp:150-192`）。
pub fn setup_positions(width: i32, height: i32, num_categories: i32) -> CraftLayout {
    let button_height = (height - 16) / num_categories.max(4);
    let mut category_buttons = Vec::new();
    for c in 0..num_categories {
        category_buttons.push(IntRect {
            x: BORDER_PIXELS as i32,
            y: BORDER_PIXELS as i32 + c * (1 + button_height),
            w: button_height,
            h: button_height,
        });
    }

    let craft_w = 100 - 2 * BORDER_PIXELS as i32;
    let craft = IntRect {
        x: width - DESC_FRAME_WIDTH + (DESC_FRAME_WIDTH - craft_w) / 2 - 1,
        y: 20,
        w: craft_w,
        h: 62,
    };

    let close = IntRect {
        x: width - 19,
        y: 0,
        w: 19,
        h: 19,
    };

    let pane = IntRect {
        x: button_height + 2 * BORDER_PIXELS as i32,
        y: BORDER_PIXELS as i32 + 2,
        w: width - (button_height + 2 * BORDER_PIXELS as i32) - DESC_FRAME_WIDTH,
        h: height - 2 * BORDER_PIXELS as i32 - 4,
    };

    CraftLayout {
        button_height,
        category_buttons,
        craft,
        close,
        pane_frame_size: (pane.w + 2, pane.h + 4),
        pane,
    }
}

/// 源 `addItem` 的排序前缀（`:367-386`）。
pub fn sort_text(result_id: i32, text: &str) -> String {
    if result_id == TILE_CLOTH {
        format!("Wool {text}")
    } else if result_id == ITEM_DYE_POWDER {
        format!("ZDye {text}")
    } else {
        text.to_string()
    }
}

/// 源 `addItem` 的分类归属：命中 `bitmask & category` 的类别下标。
pub fn assign_categories(item_category: i32, category_bitmasks: &[i32]) -> Vec<usize> {
    if item_category < 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, bitmask) in category_bitmasks.iter().enumerate() {
        if bitmask & item_category != 0 {
            out.push(i);
        }
    }
    out
}

/// 一个待检查的配方条目（源 `CItem`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftItem {
    pub result_id: i32,
    pub result_aux: i32,
    /// 源 `recipe->getItemPack().getItemInstances()`：`(id, aux, count)`。
    pub recipe_items: Vec<(i32, i32, i32)>,
}

/// 一条配方的检查结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftState {
    pub inventory_count: i32,
    /// `(id, aux, has, need)`。
    pub needed: Vec<(i32, i32, i32, i32)>,
    pub can_craft: bool,
}

/// 源 `recheckRecipes`（`:310-365`）：统计库存并判断每条配方是否可造。
pub fn recheck_recipes(items: &[CraftItem], pack: &ItemPack) -> Vec<CraftState> {
    let mut out = Vec::new();
    for item in items {
        let inventory_count = pack.get_count(ItemPack::id_for_item_instance(
            item.result_id,
            item.result_aux,
        ));
        let mut needed = Vec::new();
        let mut can_craft = true;
        for (id, aux, count) in &item.recipe_items {
            let has = if !is_any_aux_value(*id) && *aux == ANY_AUX_VALUE {
                // 该物品的 aux 有意义，但配方写的是「任意」→ 汇总 0..15
                let mut sum = 0;
                for a in 0..16 {
                    sum += pack.get_count(ItemPack::id_for_item_instance(*id, a));
                }
                sum
            } else {
                pack.get_count(ItemPack::id_for_item_instance(*id, *aux))
            };
            needed.push((*id, *aux, has, *count));
            if has < *count {
                can_craft = false;
            }
        }
        out.push(CraftState {
            inventory_count,
            needed,
            can_craft,
        });
    }
    out
}
