//! FillingContainer 容器基座（PORT-WORLD-027）。
//!
//! 源 `world/inventory/FillingContainer.h/.cpp`：槽位数组、linked slots（选择槽）、
//! add/addResource 堆叠链、removeResource 家族、查找族。save/load（MAGIC_VAL 编码）留存档卡；
//! doDrop 经 trait 钩子（掉落实体属实体层）。

use crate::item_instance::ItemInstance;

/// 源 `ContainerType`（Container.h:12-22）。
pub mod container_type {
    pub const NONE: i32 = -9;
    pub const INVENTORY: i32 = -1;
    pub const CONTAINER: i32 = 0;
    pub const WORKBENCH: i32 = 1;
    pub const FURNACE: i32 = 2;
    pub const TRAP: i32 = 3;
    pub const ENCHANTMENT: i32 = 4;
    pub const BREWING_STAND: i32 = 5;
}

/// 源 `FillingContainer::MAX_INVENTORY_STACK_SIZE`（FillingContainer.h:18）。
pub const MAX_INVENTORY_STACK_SIZE: i32 = 254;

/// 源 `Recipe::ANY_AUX_VALUE`（Recipe.h:38）。
pub const ANY_AUX_VALUE: i32 = -1;

/// isAnyAuxValue 的三个白名单 tile id：cloth(35)、stoneSlabHalf(44)、sandStone(24)（Recipe.cpp:104-107）。
pub const ANY_AUX_EXCLUDED: [i32; 3] = [35, 44, 24];

/// 源 `Recipe::isAnyAuxValue(int id)`（Recipe.cpp:100-109）。
pub fn recipe_is_any_aux_value(id: i32) -> bool {
    if id >= 256 {
        return false;
    }
    !ANY_AUX_EXCLUDED.contains(&id)
}

/// 掉落钩子（源 `doDrop`，基类只 delete item）。
pub trait ContainerDrop {
    fn do_drop(&mut self, item: ItemInstance, randomly: bool);
}

/// 默认钩子：直接丢弃（与源基类一致）。
impl ContainerDrop for FillingContainer {
    fn do_drop(&mut self, _item: ItemInstance, _randomly: bool) {}
}

/// 源 `FillingContainer`（槽位逻辑层）。
#[derive(Debug, Clone)]
pub struct FillingContainer {
    pub container_id: i32,
    pub container_type: i32,
    pub num_total_slots: i32,
    pub num_linked_slots: i32,
    /// 源 `ItemList`（vector<ItemInstance*>）；None = 空槽。
    pub items: Vec<Option<ItemInstance>>,
    /// 源 `linkedSlots[i].inventorySlot`；-1 = 无链接。
    pub linked_slots: Vec<i32>,
    pub is_creative: bool,
}

impl FillingContainer {
    /// 源构造（:11-26）。
    pub fn new(
        num_total_slots: i32,
        num_linked_slots: i32,
        container_type: i32,
        is_creative: bool,
    ) -> Self {
        FillingContainer {
            container_id: -1,
            container_type,
            num_total_slots,
            num_linked_slots,
            items: vec![None; num_total_slots as usize],
            linked_slots: if num_linked_slots > 0 {
                (0..num_linked_slots).collect()
            } else {
                Vec::new()
            },
            is_creative,
        }
    }

    /// 源 `clearInventory()`（:36-48）。
    pub fn clear_inventory(&mut self) {
        for (i, link) in self.linked_slots.iter_mut().enumerate() {
            *link = i as i32;
        }
        for i in self.num_linked_slots..self.items.len() as i32 {
            self.release(i);
        }
        self.items.truncate(self.num_total_slots as usize);
        self.items.resize(self.num_total_slots as usize, None);
    }

    /// 源 `release(int slot)`（:477-483）。
    pub fn release(&mut self, slot: i32) {
        self.items[slot as usize] = None;
    }

    /// 源 `getSlot(int tileId)`（:354-360）。
    pub fn get_slot(&self, tile_id: i32) -> i32 {
        for i in self.num_linked_slots..self.items.len() as i32 {
            if let Some(it) = &self.items[i as usize] {
                if it.id == tile_id {
                    return i;
                }
            }
        }
        -1
    }

    /// 源 `getSlot(int tileId, int data)`（:362-371）。
    pub fn get_slot_with_data(&self, tile_id: i32, data: i32) -> i32 {
        for i in self.num_linked_slots..self.items.len() as i32 {
            if let Some(it) = &self.items[i as usize] {
                if it.id == tile_id && it.aux_value == data {
                    return i;
                }
            }
        }
        -1
    }

    /// 源 `getNonEmptySlot(int tileId)`（:373-379）。
    pub fn get_non_empty_slot(&self, tile_id: i32) -> i32 {
        for i in self.num_linked_slots..self.items.len() as i32 {
            if let Some(it) = &self.items[i as usize] {
                if it.id == tile_id && it.count > 0 {
                    return i;
                }
            }
        }
        -1
    }

    /// 源 `getNonEmptySlot(int tileId, int data)`（:381-391）。
    pub fn get_non_empty_slot_with_data(&self, tile_id: i32, data: i32) -> i32 {
        for i in self.num_linked_slots..self.items.len() as i32 {
            if let Some(it) = &self.items[i as usize] {
                if it.id == tile_id && it.aux_value == data && it.count > 0 {
                    return i;
                }
            }
        }
        -1
    }

    /// 源 `getFreeSlot()`（:469-475）。
    pub fn get_free_slot(&self) -> i32 {
        for i in self.num_linked_slots..self.items.len() as i32 {
            if self.items[i as usize]
                .map(|it| it.is_null())
                .unwrap_or(true)
            {
                return i;
            }
        }
        -1
    }

    /// 源 `getNumEmptySlots()`（:393-400）。
    pub fn num_empty_slots(&self) -> i32 {
        let mut n = 0;
        for i in self.num_linked_slots..self.items.len() as i32 {
            if self.items[i as usize]
                .map(|it| it.is_null())
                .unwrap_or(true)
            {
                n += 1;
            }
        }
        n
    }

    /// 源 `getSlotWithRemainingSpace(item)`（:406-418）——从 0 遍历（含 linked 区槽位）。
    pub fn slot_with_remaining_space(&self, item: &ItemInstance) -> i32 {
        for i in 0..self.items.len() as i32 {
            if let Some(it) = &self.items[i as usize] {
                let item_def_max = item_table_max_stack(it.id);
                if it.id == item.id
                    && it.is_stackable()
                    && it.count < item_def_max
                    && it.count < self.max_stack_size()
                    && (!it.stacked_by_data() || it.aux_value == item.aux_value)
                {
                    return i;
                }
            }
        }
        -1
    }

    /// 源 `addResource(item)`（:420-467）。返回未放入的 count。
    pub fn add_resource(&mut self, item: &ItemInstance) -> i32 {
        let mut count = item.count;
        let item_def_max = item_table_max_stack(item.id);
        if item_def_max == 1 {
            let slot = self.get_free_slot();
            if slot < 0 {
                return count;
            }
            if self.items[slot as usize]
                .map(|it| it.is_null())
                .unwrap_or(true)
            {
                self.items[slot as usize] = Some(*item);
                self.link_empty_slot(slot);
            }
            return 0;
        }

        let mut slot = self.slot_with_remaining_space(item);
        if slot < 0 {
            slot = self.get_free_slot();
        }
        if slot < 0 {
            return count;
        }
        let slot_us = slot as usize;
        if self.items[slot_us].map(|it| it.is_null()).unwrap_or(true) {
            self.items[slot_us] = Some(ItemInstance::new(item.id, 0, item.aux_value));
        }
        self.link_empty_slot(slot);

        let mut to_add = count;
        let slot_item = self.items[slot_us].unwrap();
        if to_add > item_def_max - slot_item.count {
            to_add = item_def_max - slot_item.count;
        }
        if to_add > self.max_stack_size() - slot_item.count {
            to_add = self.max_stack_size() - slot_item.count;
        }
        if to_add == 0 {
            return count;
        }
        count -= to_add;
        self.items[slot_us].as_mut().unwrap().count += to_add;
        count
    }

    /// 源 `addItem(item)`（:500-517）：塞入首个 NULL 槽返回槽位；满则扩容（creative）或丢弃返回 0。
    pub fn add_item(&mut self, item: ItemInstance) -> i32 {
        for i in self.num_linked_slots..self.items.len() as i32 {
            if self.items[i as usize].is_none() {
                self.items[i as usize] = Some(item);
                return i;
            }
        }
        let new_size = self.items.len() as i32 + 1;
        if self.is_creative && new_size > self.num_total_slots {
            self.num_total_slots = new_size;
        }
        if new_size <= self.num_total_slots {
            self.items.push(Some(item));
            return new_size - 1;
        }
        0
    }

    /// 源 `add(item)`（:112-147）。返回是否全部放入。
    pub fn add(&mut self, item: &mut ItemInstance) -> bool {
        if self.is_creative {
            return true;
        }
        if item.is_null() {
            return true;
        }
        if !item.is_damaged() {
            let mut last_size;
            loop {
                last_size = item.count;
                item.count = self.add_resource(item);
                if !(item.count > 0 && item.count < last_size) {
                    break;
                }
            }
            return item.count < last_size;
        }
        let slot = self.get_free_slot();
        if slot >= 0 {
            self.items[slot as usize] = Some(*item);
            self.link_empty_slot(slot);
            item.count = 0;
            return true;
        }
        false
    }

    /// 源 `removeResource(int type)`（:50-59）。
    pub fn remove_resource_of_type(&mut self, tile_id: i32) -> bool {
        if self.is_creative {
            return true;
        }
        let slot = self.get_slot(tile_id);
        if slot < 0 {
            return false;
        }
        let item = self.items[slot as usize].as_mut().unwrap();
        item.count -= 1;
        if item.count <= 0 {
            self.clear_slot(slot);
        }
        true
    }

    /// 源 `removeResource(item, requireExactAux)`（:65-93）。返回剩余未移除的 count。
    pub fn remove_resource(&mut self, item: &ItemInstance, require_exact_aux: bool) -> i32 {
        if self.is_creative {
            return 0;
        }
        let mut count = item.count;
        while count > 0 {
            let slot = if !require_exact_aux
                && (recipe_is_any_aux_value(item.id) || item.aux_value == ANY_AUX_VALUE)
            {
                self.get_non_empty_slot(item.id)
            } else {
                self.get_non_empty_slot_with_data(item.id, item.aux_value)
            };
            if slot < 0 {
                return count;
            }
            let slot_us = slot as usize;
            let slot_count = self.items[slot_us].as_ref().unwrap().count;
            let to_remove = count.min(slot_count);
            self.items[slot_us].as_mut().unwrap().count -= to_remove;
            count -= to_remove;
            if self.items[slot_us].as_ref().unwrap().count <= 0 {
                self.clear_slot(slot);
            }
        }
        0
    }

    /// 源 `removeResource(item)`（:61-63）。
    pub fn remove_resource_exact(&mut self, item: &ItemInstance) -> bool {
        self.remove_resource(item, false) == 0
    }

    /// 源 `hasResource(int type)`（:95-103）。
    pub fn has_resource(&self, tile_id: i32) -> bool {
        if self.is_creative {
            return true;
        }
        self.get_slot(tile_id) >= 0
    }

    /// 源 `removeItem(slot, count)`（:149-176）：源实现返回空实例。
    pub fn remove_item(&mut self, slot: i32, mut count: i32) -> ItemInstance {
        if let Some(item) = self.get_item_mut(slot) {
            if count > item.count {
                count = item.count;
            }
            item.count -= count;
            if item.count <= 0 {
                self.clear_slot(slot);
            }
        }
        ItemInstance::null()
    }

    /// 源 `swapSlots(from, to)`（:105-110）。
    pub fn swap_slots(&mut self, from: i32, to: i32) {
        self.items.swap(from as usize, to as usize);
    }

    /// 源 `clearSlot(slot)`（:485-498）。
    pub fn clear_slot(&mut self, slot: i32) {
        if slot < 0 {
            return;
        }
        if slot < self.num_linked_slots {
            let inv = self.linked_slots[slot as usize];
            self.release(inv);
            self.linked_slots[slot as usize] = -1;
        } else {
            self.release(slot);
        }
        self.compress_linked_slot_list(slot);
    }

    /// 源 `getItem(slot)`（:293-303）。
    pub fn get_item(&self, slot: i32) -> Option<ItemInstance> {
        if slot < 0 || slot >= self.num_total_slots {
            return None;
        }
        if slot >= self.num_linked_slots {
            return self.items[slot as usize];
        }
        self.get_linked(slot)
    }

    /// get_item 的可变版本（removeItem 内部用）。
    fn get_item_mut(&mut self, slot: i32) -> Option<&mut ItemInstance> {
        if slot < 0 || slot >= self.num_total_slots {
            return None;
        }
        if slot >= self.num_linked_slots {
            return self.items[slot as usize].as_mut();
        }
        let linked = self.linked_slots[slot as usize];
        if linked >= self.num_linked_slots && linked < self.num_total_slots {
            return self.items[linked as usize].as_mut();
        }
        None
    }

    /// 源 `setItem(slot, item)`（:178-188）。
    pub fn set_item(&mut self, slot: i32, item: Option<&ItemInstance>) {
        if slot < 0 || slot >= self.num_total_slots {
            return;
        }
        self.items[slot as usize] = item.copied();
    }

    /// 源 `getContainerSize()`（:284-291）。
    pub fn container_size(&self) -> i32 {
        self.num_total_slots
    }

    /// 源 `getMaxStackSize()`（:310-313）。
    pub fn max_stack_size(&self) -> i32 {
        MAX_INVENTORY_STACK_SIZE
    }

    /// 源 `contains(item)`（:346-352）。
    pub fn contains(&self, item: &ItemInstance) -> bool {
        self.items
            .iter()
            .any(|it| it.as_ref().map(|x| x.matches(item)).unwrap_or(false))
    }

    /// 源 `linkSlot(sel, inv, propagate)`（:560-579）。
    pub fn link_slot(&mut self, selection_slot: i32, inventory_slot: i32, propagate: bool) -> bool {
        if selection_slot < 0 || selection_slot >= self.num_linked_slots {
            return false;
        }
        if inventory_slot < self.num_linked_slots || inventory_slot >= self.num_total_slots {
            return false;
        }
        if inventory_slot == self.linked_slots[selection_slot as usize] {
            return false;
        }
        if propagate {
            let mut i = 0;
            while i < self.num_linked_slots - 1 {
                if self.linked_slots[i as usize] == inventory_slot {
                    break;
                }
                i += 1;
            }
            while i > selection_slot {
                self.linked_slots[i as usize] = self.linked_slots[(i - 1) as usize];
                i -= 1;
            }
        }
        self.linked_slots[selection_slot as usize] = inventory_slot;
        true
    }

    /// 源 `linkEmptySlot(inv)`（:581-596）。
    pub fn link_empty_slot(&mut self, inventory_slot: i32) -> bool {
        for i in 0..self.num_linked_slots {
            if self.linked_slots[i as usize] == inventory_slot {
                return true;
            }
        }
        for i in 0..self.num_linked_slots {
            if self.get_linked(i).is_none() {
                self.linked_slots[i as usize] = inventory_slot;
                return true;
            }
        }
        false
    }

    /// 源 `getLinked(slot)`（:616-624）。
    pub fn get_linked(&self, slot: i32) -> Option<ItemInstance> {
        if slot < self.num_linked_slots && slot >= 0 {
            let i = self.linked_slots[slot as usize];
            if i >= self.num_linked_slots && i < self.num_total_slots {
                return self.items[i as usize];
            }
            return None;
        }
        None
    }

    /// 源 `compressLinkedSlotList(slot)`（:598-609）。
    pub fn compress_linked_slot_list(&mut self, slot: i32) {
        let mut j = 0;
        let mut i = slot;
        loop {
            i += 1;
            if i >= self.num_linked_slots {
                break;
            }
            let src = self.linked_slots[i as usize];
            self.linked_slots[(i - j) as usize] = src;
            if self.get_linked(i).is_none() {
                j += 1;
            }
        }
        for k in (i - j)..i {
            self.linked_slots[k as usize] = -1;
        }
    }

    /// 源 `replace(items, maxCount)`（:525-536）。
    pub fn replace(&mut self, new_items: &[Option<ItemInstance>], max_count: i32) {
        self.clear_inventory();
        let max_count = if max_count < 0 {
            new_items.len() as i32
        } else {
            (new_items.len() as i32).min(max_count)
        };
        let base = self.num_linked_slots;
        let i_max = (self.container_size() - base).min(max_count);
        for i in 0..i_max {
            self.replace_slot(base + i, new_items[i as usize]);
        }
    }

    /// 源 `replaceSlot(slotId, ins)`（:538-547）。
    pub fn replace_slot(&mut self, slot_id: i32, ins: Option<ItemInstance>) {
        if let Some(ins) = ins {
            self.items[slot_id as usize] = Some(ins);
        } else {
            self.release(slot_id);
        }
    }
}

/// 物品级 maxStack 查询（025 注册表）；无效 id 返回 0。
fn item_table_max_stack(id: i32) -> i32 {
    crate::item_table::item(id)
        .map(|d| d.max_stack)
        .unwrap_or(0)
}
