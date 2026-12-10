//! 快捷栏选中槽（源 world/entity/player/Inventory.cpp 的 selectSlot 等）。
//! 对应 PORT-CLIENT-058：越界检查、选中槽、getSelectionSize。

pub const MAX_SELECTION_SIZE: i32 = 9;

pub fn select_slot(selected: i32, slot: i32) -> i32 {
    if (0..MAX_SELECTION_SIZE).contains(&slot) {
        slot
    } else {
        selected
    }
}

pub fn get_selection_size() -> i32 {
    MAX_SELECTION_SIZE
}
