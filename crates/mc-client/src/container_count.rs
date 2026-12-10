//! 容器空槽计数（源 world/inventory/FillingContainer.cpp）。
//! 对应 PORT-CLIENT-055：getNumEmptySlots、getNumLinkedSlots。

pub fn num_empty_slots(linked_slots: usize, items: &[Option<i32>]) -> i32 {
    let mut count = 0;
    for item in items.iter().skip(linked_slots) {
        if item.is_none() {
            count += 1;
        }
    }
    count
}

pub fn num_linked_slots(linked_slots: i32) -> i32 {
    linked_slots
}
