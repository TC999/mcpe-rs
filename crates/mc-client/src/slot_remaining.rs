//! 容器剩余空间匹配（源 world/inventory/FillingContainer.cpp 的 getSlotWithRemainingSpace）。
//! 对应 PORT-CLIENT-056：找第一个可合并的同 id 槽位。

pub struct SlotItem {
    pub id: i32,
    pub count: i32,
    pub max_stack: i32,
    pub aux: i32,
    pub is_stackable: bool,
    pub stacked_by_data: bool,
}

/// 源 getSlotWithRemainingSpace。
pub fn slot_with_remaining_space(
    items: &[Option<SlotItem>],
    item: &SlotItem,
    container_max_stack: i32,
) -> i32 {
    for (i, slot) in items.iter().enumerate() {
        let Some(existing) = slot else { continue };
        if existing.id == item.id
            && existing.is_stackable
            && existing.count < existing.max_stack
            && existing.count < container_max_stack
            && (!existing.stacked_by_data || existing.aux == item.aux)
        {
            return i as i32;
        }
    }
    -1
}
