//! 容器 setItem 堆叠上限（源 ChestTileEntity.cpp 的 setItem 纯逻辑）。
//! 对应 PORT-CLIENT-053：放入物品、超上限截断、变更标记。

pub fn set_item(item_count: Option<i32>, max_stack: i32) -> (Option<i32>, bool) {
    let Some(count) = item_count else {
        return (None, true); // item == NULL → 空槽并 setChanged
    };
    let count = if count > max_stack { max_stack } else { count };
    (Some(count), true)
}
