//! 容器 getItem 边界（源 world/inventory/FillingContainer.cpp）。
//! 对应 PORT-CLIENT-054：getContainerSize、getItem 的越界与链/实槽判定。

pub struct FillingContainer {
    /// 源 numTotalSlots。
    pub total_slots: i32,
    /// 源 numLinkedSlots。
    pub linked_slots: i32,
    /// 源 items（实际物品数组）。
    pub items: Vec<Option<i32>>,
    /// 源 linkedSlots 的 inventorySlot 映射。
    pub links: Vec<i32>,
}

impl FillingContainer {
    /// 源 getContainerSize。
    pub fn container_size(&self) -> i32 {
        self.total_slots
    }

    /// 源 getItem（简化：链槽经 links 映射，实槽直接索引）。
    pub fn get_item(&self, slot: i32) -> Option<i32> {
        if slot < 0 || slot >= self.total_slots {
            return None;
        }
        let idx = if slot >= self.linked_slots {
            slot as usize
        } else {
            self.links.get(slot as usize).copied().unwrap_or(slot) as usize
        };
        self.items.get(idx).copied().flatten()
    }
}
