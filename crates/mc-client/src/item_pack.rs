//! 物品包与辅助判定（源 `world/item/crafting/Recipe.cpp` 的 `ItemPack`）。
//!
//! 对应 PORT-CLIENT-035：id 编码（`id*512 + aux`，`-1` 表示任意 aux）、按 id 的计数聚合、
//! 「可复制份数」计算，以及 `Recipe::isAnyAuxValue` 的方块白名单。

use std::collections::BTreeMap;

/// 源 `Tile` 中参与 aux 判定的方块 id。
pub const TILE_CLOTH: i32 = 35;
pub const TILE_STONE_SLAB_HALF: i32 = 44;
pub const TILE_SANDSTONE: i32 = 24;

/// 源 `Recipes::ANY_AUX_VALUE`（编码为 `-1`）。
pub const ANY_AUX_VALUE: i32 = -1;

/// 源 `ItemPack`：`id -> count` 的有序表（`std::map` 语义）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemPack {
    pub items: BTreeMap<i32, i32>,
}

impl ItemPack {
    /// 源 `add(id, count=1)`：累加。
    pub fn add(&mut self, id: i32, count: i32) {
        *self.items.entry(id).or_insert(0) += count;
    }

    /// 源 `getCount`。
    pub fn get_count(&self, id: i32) -> i32 {
        *self.items.get(&id).unwrap_or(&0)
    }

    /// 源 `getMaxMultipliesOf`：逐项取 `mine / need` 的最小值（初始 99）。
    pub fn get_max_multiplies_of(&self, need: &ItemPack) -> i32 {
        if need.items.is_empty() {
            return 0;
        }
        let mut min_count = 99;
        for (id, need_count) in need.items.iter() {
            if *id <= 0 {
                continue;
            }
            let Some(mine) = self.items.get(id) else {
                return 0;
            };
            if *need_count == 0 {
                return 0;
            }
            let count = mine / need_count;
            if count == 0 {
                return 0;
            }
            min_count = min_count.min(count);
        }
        min_count
    }

    /// 源 `getItemInstances`：按 id 升序返回 `(id, count)`。
    pub fn get_item_instances(&self) -> Vec<(i32, i32)> {
        self.items.iter().map(|(id, c)| (*id, *c)).collect()
    }

    /// 源 `getIdForItemInstance`：`id*512 + (anyAux ? -1 : aux)`。
    pub fn id_for_item_instance(item_id: i32, aux: i32) -> i32 {
        let any_aux = is_any_aux_value(item_id);
        item_id * 512 + if any_aux { ANY_AUX_VALUE } else { aux }
    }

    /// 源 `getIdForItemInstanceAnyAux`。
    pub fn id_for_item_instance_any_aux(item_id: i32) -> i32 {
        item_id * 512 - 1
    }

    /// 源 `getItemInstanceForId`：`id += 256; (id/512, (id&511)-256)`。
    pub fn item_instance_for_id(id: i32) -> (i32, i32) {
        let id = id + 256;
        (id / 512, (id & 511) - 256)
    }
}

/// 源 `Recipe::isAnyAuxValue`：非方块恒 false；布/半砖/砂岩**不是**任意 aux。
pub fn is_any_aux_value(id: i32) -> bool {
    if id >= 256 {
        return false;
    }
    !matches!(id, TILE_CLOTH | TILE_STONE_SLAB_HALF | TILE_SANDSTONE)
}
