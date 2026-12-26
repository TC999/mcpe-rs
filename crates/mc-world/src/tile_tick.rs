//! 源 `Tile::tick` 虚派发与 `Tile::shouldTick[]` 表（PORT-NET-109 · ADR-002 阶段 4b-3c-2）。
//!
//! `should_tick` = 源 `Tile::shouldTick[id]`（`Tile.cpp:55` `bool Tile::shouldTick[] = {false};`，
//! `setTicking(true)`（`Tile.cpp:694-697`）注册的 21 个 id）；`tick_tile` = `Tile::tiles[id]->tick(...)` 分派点。

use crate::level::Level;

/// 源 `Tile::shouldTick[id]`（`Tile.cpp:55` + 各构造 `setTicking(true)`）：
///
/// - GrassTile 2（GrassTile.cpp:9）；
/// - LiquidTileDynamic 8/10（LiquidTile.h:141）；LiquidTileStatic 仅 lava 11（LiquidTileStatic.h:17-18；9 为 false）；
/// - LeafTile 18/254（LeafTile.h:36）；
/// - Bush 37/38（Bush.h:17/23）；Mushroom 39/40（Mushroom.cpp:8）；
/// - TorchTile 50（TorchTile.h:20）；CropTile 59（CropTile.cpp:7）；FarmTile 60（FarmTile.h:18）；
/// - RedStoneOreTile 73/74（RedStoneOreTile.h:21）；TopSnowTile 78（TopSnowTile.h:20）；
/// - IceTile 79（IceTile.h:19）；SnowTile 80（SnowTile.h:19）；CactusTile 81（CactusTile.h:23）；
/// - ReedTile 83（ReedTile.h:21）；StemTile 105（StemTile.cpp:5）。
pub fn should_tick(id: i32) -> bool {
    matches!(
        id,
        2 | 8
            | 10
            | 11
            | 18
            | 37
            | 38
            | 39
            | 40
            | 50
            | 59
            | 60
            | 73
            | 74
            | 78
            | 79
            | 80
            | 81
            | 83
            | 105
            | 254
    )
}

/// 源 `Tile::tiles[id]->tick(this, x, y, z, &random)` 的虚派发点（`Level.cpp:328-330`）。
///
/// **差异登记**：`shouldTick` 的 21 个方块的 `Tile::tick` 覆写当前均未移植 → 本函数 no-op；
/// 调度骨架（采样坐标/`shouldTick` 判定/`_randValue` 序列）已与源一致，后续卡（4b-3c-3）逐批填实现。
/// （`HeavyTile::tick` 由 `onPlace`/计划刻 `addToTickNextTick` 触发，不在 `shouldTick` 表内。）
pub fn tick_tile(_level: &mut Level, _id: i32, _x: i32, _y: i32, _z: i32) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_tick_matches_source_set_ticking() {
        for id in [
            2, 8, 10, 11, 18, 37, 38, 39, 40, 50, 59, 60, 73, 74, 78, 79, 80, 81, 83, 105, 254,
        ] {
            assert!(should_tick(id), "id {id} must tick");
        }
        for id in [
            0, 1, 3, 7, 9, 12, 13, 17, 19, 36, 41, 49, 51, 58, 61, 72, 75, 76, 77, 82, 84, 95, 104,
            106, 253, 255,
        ] {
            assert!(!should_tick(id), "id {id} must not tick");
        }
    }
}
