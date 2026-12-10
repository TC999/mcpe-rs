//! 容器空槽分配（源 world/inventory/FillingContainer.cpp 的 getFreeSlot）。
//! 对应 PORT-CLIENT-057：从链槽到数组尾找第一个空槽。

pub fn get_free_slot(linked_slots: usize, items: &[Option<i32>]) -> i32 {
    for (i, item) in items.iter().enumerate().skip(linked_slots) {
        if item.is_none() {
            return i as i32;
        }
    }
    -1
}

pub struct FreeSlotResult {
    pub slot: i32,
    pub count: i32,
    pub ok: bool,
}

/// 源 add（用空槽 clone 物品、count=0）的纯逻辑。
pub fn add_to_free_slot(
    items: &mut [Option<i32>],
    linked_slots: usize,
    item_id: i32,
    item_count: i32,
) -> FreeSlotResult {
    let slot = get_free_slot(linked_slots, items);
    if slot < 0 {
        return FreeSlotResult {
            slot: -1,
            count: item_count,
            ok: false,
        };
    }
    items[slot as usize] = Some(item_id);
    FreeSlotResult {
        slot,
        count: 0,
        ok: true,
    }
}
