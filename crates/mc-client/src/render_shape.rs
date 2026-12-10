//! 方块渲染形状白名单（源 client/renderer/TileRenderer.cpp 的 canRender，常量见 world/level/tile/Tile.h）。
//! 对应 PORT-CLIENT-079：5 种可 3D 渲染的形状。

pub const SHAPE_INVISIBLE: i32 = -1;
pub const SHAPE_BLOCK: i32 = 0;
pub const SHAPE_CROSS_TEXTURE: i32 = 1;
pub const SHAPE_TORCH: i32 = 2;
pub const SHAPE_FIRE: i32 = 3;
pub const SHAPE_WATER: i32 = 4;
pub const SHAPE_RED_DUST: i32 = 5;
pub const SHAPE_ROWS: i32 = 6;
pub const SHAPE_DOOR: i32 = 7;
pub const SHAPE_LADDER: i32 = 8;
pub const SHAPE_RAIL: i32 = 9;
pub const SHAPE_STAIRS: i32 = 10;
pub const SHAPE_FENCE: i32 = 11;
pub const SHAPE_LEVER: i32 = 12;
pub const SHAPE_CACTUS: i32 = 13;
pub const SHAPE_BED: i32 = 14;
pub const SHAPE_DIODE: i32 = 15;
pub const SHAPE_IRON_FENCE: i32 = 18;
pub const SHAPE_STEM: i32 = 19;
pub const SHAPE_FENCE_GATE: i32 = 21;

/// 源 TileRenderer::canRender。
pub fn can_render_shape(render_shape: i32) -> bool {
    matches!(
        render_shape,
        SHAPE_BLOCK | SHAPE_CACTUS | SHAPE_STAIRS | SHAPE_FENCE | SHAPE_FENCE_GATE
    )
}

/// 组合判定：手持物品是否走 3D 方块渲染。
pub fn held_item_uses_3d(item_id: i32, render_shape: i32) -> bool {
    item_id < 256 && can_render_shape(render_shape)
}
