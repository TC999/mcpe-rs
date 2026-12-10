//! 手持物品 ID 重映射与图标 UV（源 client/renderer/ItemInHandRenderer.cpp 的 renderItem）。
//! 对应 PORT-CLIENT-077：spare slot 重映射、图标 UV 计算。

pub const TILE_CLOTH: i32 = 35;
pub const TILE_TREE_TRUNK: i32 = 17;
pub const TILE_SAPLING: i32 = 6;
pub const TILE_STONE_SLAB_HALF: i32 = 44;
pub const TILE_LEAVES: i32 = 18;
pub const LEAF_TYPE_MASK: i32 = 3;

/// 源 renderItem 的 itemId 重映射（用于不同 data 的图形）。
pub fn remap_item_id(item_id: i32, aux: i32) -> i32 {
    if item_id == TILE_CLOTH {
        200 + aux
    } else if item_id == TILE_TREE_TRUNK {
        216 + aux
    } else if item_id == TILE_SAPLING {
        220 + aux
    } else if item_id == TILE_STONE_SLAB_HALF {
        224 + aux
    } else if item_id == TILE_LEAVES {
        232 + (aux & LEAF_TYPE_MASK)
    } else {
        item_id
    }
}

/// 源 flat 分支的图标 UV（u0/u1/v0/v1）。
pub fn item_icon_uv(item_icon: i32) -> (f32, f32, f32, f32) {
    let up = item_icon & 15;
    let vp = item_icon >> 4;
    let u1 = (up * 16) as f32 / 256.0;
    let u0 = (up * 16) as f32 / 256.0 + 15.99 / 256.0;
    let v0 = (vp * 16) as f32 / 256.0;
    let v1 = (vp * 16) as f32 / 256.0 + 15.99 / 256.0;
    (u0, u1, v0, v1)
}

/// 源判断：物品 id < 256 且方块可渲染 → 用 3D 方块渲染，否则用 flat 图标。
pub fn uses_3d_render(item_id: i32, tile_can_render: bool) -> bool {
    item_id < 256 && tile_can_render
}
