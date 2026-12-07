//! 方块属性表（由 `tools/golden/extract_tiles.py` 从源生成，请勿手改）。
//!
//! 数据来源：`cpp/handheld/src/world/level/tile/Tile.cpp` 的 `Tile::initTiles()`。
//! 重新生成：`python tools/golden/extract_tiles.py`
//!
//! 每行：(id, material, destroySpeed, explosionResistance, lightBlock, lightEmission, srcLine)
//! 注意：`lightBlock = -1` 表示源未显式调用 `setLightBlock`，
//!       此时由 `Tile::init()` 的 `lightBlock[id] = isSolidRender() ? 255 : 0` 决定。

use crate::material::materials;
use crate::material::Material;

/// 常用方块 ID（源 `Tile::initTiles`，`Tile.cpp:161-268`）。
pub mod tile_id {
    /// `Tile::rock`（`Tile.cpp:161`）。
    pub const ROCK: u8 = 1;
    /// `Tile::grass`（`Tile.cpp:162`）。
    pub const GRASS: u8 = 2;
    /// `Tile::dirt`（`Tile.cpp:163`）。
    pub const DIRT: u8 = 3;
    /// `Tile::calmWater`（`Tile.cpp:169`）。
    pub const CALM_WATER: u8 = 9;
    /// `Tile::sand`（`Tile.cpp:172`）。
    pub const SAND: u8 = 12;
    /// `Tile::gravel`（`Tile.cpp:173`）。
    pub const GRAVEL: u8 = 13;
    /// `Tile::sandStone`（`Tile.cpp:183`）。
    pub const SAND_STONE: u8 = 24;
    /// `Tile::ice`（`Tile.cpp:227`）。
    pub const ICE: u8 = 79;
    /// `Tile::unbreakable`（`Tile.cpp:167`）。
    pub const UNBREAKABLE: u8 = 7;
    /// `Tile::cactus`（`Tile.cpp:229`）。
    pub const CACTUS: u8 = 81;
    /// `Tile::clay`（`Tile.cpp:230`）。
    pub const CLAY: u8 = 82;
    /// `Tile::farmland`（`Tile.cpp:211`）。
    pub const FARMLAND: u8 = 60;
    /// `Tile::treeTrunk`（`Tile.cpp:177`）。
    pub const TREE_TRUNK: u8 = 17;
    /// `Tile::leaves`（`Tile.cpp:178`）。
    pub const LEAVES: u8 = 18;
}

/// 方块属性（源的 `Tile` 实例数据字段）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileDef {
    pub id: u8,
    pub material: Material,
    pub destroy_speed: f32,
    pub explosion_resistance: f32,
    /// 源 `Tile::lightBlock[id]`；`-1` 表示未显式设置（由 init 派生）。
    pub light_block: i32,
    /// 源 `Tile::lightEmission[id]`。
    pub light_emission: i32,
}

/// 源 `Tile::initTiles()` 的完整方块表（89 项，按 id 升序）。
pub static TILES: [(u8, Material, f32, f32, i32, i32); 89] = [
    (1, materials::STONE, 1.5, 30.0, -1, 0),
    (2, materials::STONE, 0.6, 3.0, -1, 0),
    (3, materials::STONE, 0.5, 2.5, -1, 0),
    (4, materials::STONE, 2.0, 30.0, -1, 0),
    (5, materials::WOOD, 2.0, 15.0, -1, 0),
    (6, materials::STONE, 0.0, 0.0, -1, 0),
    (7, materials::STONE, -1.0, 18000000.0, -1, 0),
    (8, materials::WATER, 100.0, 500.0, 3, 0),
    (9, materials::WATER, 100.0, 500.0, 3, 0),
    (10, materials::LAVA, 0.0, 0.0, 255, 15),
    (11, materials::LAVA, 100.0, 500.0, 255, 15),
    (12, materials::STONE, 0.5, 2.5, -1, 0),
    (13, materials::STONE, 0.6, 3.0, -1, 0),
    (14, materials::STONE, 3.0, 15.0, -1, 0),
    (15, materials::STONE, 3.0, 15.0, -1, 0),
    (16, materials::STONE, 3.0, 15.0, -1, 0),
    (17, materials::STONE, 2.0, 10.0, -1, 0),
    (18, materials::STONE, 0.2, 1.0, 1, 0),
    (20, materials::GLASS, 0.3, 1.5, -1, 0),
    (21, materials::STONE, 3.0, 15.0, -1, 0),
    (22, materials::STONE, 3.0, 15.0, -1, 0),
    (24, materials::STONE, 0.8, 4.0, -1, 0),
    (26, materials::STONE, 0.2, 1.0, -1, 0),
    (30, materials::STONE, 4.0, 20.0, 1, 0),
    (31, materials::STONE, 0.0, 0.0, -1, 0),
    (35, materials::STONE, 0.8, 4.0, -1, 0),
    (37, materials::STONE, 0.0, 0.0, -1, 0),
    (38, materials::STONE, 0.0, 0.0, -1, 0),
    (39, materials::STONE, 0.0, 0.0, -1, 1),
    (40, materials::STONE, 0.0, 0.0, -1, 0),
    (41, materials::STONE, 3.0, 30.0, -1, 0),
    (42, materials::STONE, 5.0, 30.0, -1, 0),
    (43, materials::STONE, 2.0, 30.0, -1, 0),
    (44, materials::STONE, 2.0, 30.0, -1, 0),
    (45, materials::STONE, 2.0, 30.0, -1, 0),
    (46, materials::STONE, 0.0, 0.0, -1, 0),
    (47, materials::STONE, 1.5, 7.5, -1, 0),
    (48, materials::STONE, 2.0, 30.0, -1, 0),
    (49, materials::STONE, 10.0, 6000.0, -1, 0),
    (50, materials::STONE, 0.0, 0.0, -1, 14),
    (51, materials::STONE, 0.0, 0.0, -1, 15),
    (53, materials::STONE, 0.0, 0.0, -1, 0),
    (54, materials::STONE, 2.5, 12.5, -1, 0),
    (56, materials::STONE, 3.0, 15.0, -1, 0),
    (57, materials::STONE, 5.0, 30.0, -1, 0),
    (58, materials::STONE, 2.5, 12.5, -1, 0),
    (59, materials::STONE, 0.0, 0.0, -1, 0),
    (60, materials::STONE, 0.6, 3.0, -1, 0),
    (61, materials::STONE, 3.5, 17.5, -1, 0),
    (62, materials::STONE, 3.5, 17.5, -1, 13),
    (63, materials::STONE, 1.0, 5.0, -1, 0),
    (64, materials::WOOD, 3.0, 15.0, -1, 0),
    (65, materials::STONE, 0.4, 2.0, -1, 0),
    (67, materials::STONE, 0.0, 0.0, -1, 0),
    (68, materials::STONE, 1.0, 5.0, -1, 0),
    (71, materials::METAL, 5.0, 25.0, -1, 0),
    (73, materials::STONE, 3.0, 15.0, -1, 0),
    (74, materials::STONE, 3.0, 15.0, -1, 9),
    (78, materials::STONE, 0.1, 0.5, -1, 0),
    (79, materials::STONE, 0.5, 2.5, 3, 0),
    (80, materials::STONE, 0.2, 1.0, -1, 0),
    (81, materials::STONE, 0.4, 2.0, -1, 0),
    (82, materials::STONE, 0.6, 3.0, -1, 0),
    (83, materials::STONE, 0.0, 0.0, -1, 0),
    (85, materials::STONE, 2.0, 15.0, -1, 0),
    (87, materials::STONE, 0.4, 2.0, -1, 0),
    (89, materials::GLASS, 0.3, 1.5, -1, 15),
    (95, materials::STONE, -1.0, 18000000.0, -1, 0),
    (96, materials::WOOD, 3.0, 15.0, -1, 0),
    (98, materials::STONE, 1.5, 30.0, -1, 0),
    (102, materials::GLASS, 0.3, 1.5, -1, 0),
    (103, materials::STONE, 1.0, 5.0, -1, 0),
    (105, materials::STONE, 0.0, 0.0, -1, 0),
    (107, materials::STONE, 2.0, 15.0, -1, 0),
    (108, materials::STONE, 0.0, 0.0, -1, 0),
    (109, materials::STONE, 0.0, 0.0, -1, 0),
    (112, materials::STONE, 2.0, 30.0, -1, 0),
    (114, materials::STONE, 0.0, 0.0, -1, 0),
    (128, materials::STONE, 0.0, 0.0, -1, 0),
    (155, materials::STONE, 0.8, 4.0, -1, 0),
    (156, materials::STONE, 0.0, 0.0, -1, 0),
    (245, materials::STONE, 2.5, 12.5, -1, 0),
    (246, materials::STONE, 10.0, 6000.0, -1, 13),
    (247, materials::METAL, 3.0, 15.0, -1, 0),
    (248, materials::DIRT, 1.0, 5.0, -1, 0),
    (249, materials::DIRT, 1.0, 5.0, -1, 0),
    (253, materials::STONE, 0.0, 0.0, -1, 0),
    (254, materials::STONE, 0.2, 1.0, 1, 0),
    (255, materials::DIRT, 0.0, 0.0, -1, 0),
];

/// 按 id 查找方块属性。
pub fn tile(id: u8) -> Option<TileDef> {
    TILES.iter().find(|t| t.0 == id).map(|t| TileDef {
        id: t.0,
        material: t.1,
        destroy_speed: t.2,
        explosion_resistance: t.3,
        light_block: t.4,
        light_emission: t.5,
    })
}
/// 非实心方块 ID（源 `Tile::solid[id] = false`）。
///
/// 由各子类覆写 `isSolidRender()` 返回 false 决定。
/// 数据来源：`tools/golden/extract_tiles.py` 解析 `Tile::initTiles` 的类名。
///
/// **注意 1**：`LeafTile::isSolidRender()` 返回 `!allowSame`，而 `allowSame` 由构造参数
/// `false` 初始化（`LeafTile.h:32`），故树叶 **是实心的**，不在本表中。
///
/// **注意 2（关键）**：ID **0（空气）** 必须包含。
/// 源 `Tile.cpp:52` 的 `bool Tile::solid[] = {false};` 让整个数组零初始化，
/// 而 `initTiles` 中 id=0 没有方块实例，故 `solid[0]` **保持 false**。
/// 漏掉 0 会导致 `!is_solid(0)` 为 false，**树叶永远无法放置**（本卡实测踩过此坑）。
pub const NON_SOLID_IDS: [u8; 27] = [
    0, 8, 9, 10, 11, 30, 37, 38, 50, 51, 53, 60, 63, 65, 67, 68, 78, 81, 83, 85, 102, 107, 108,
    109, 114, 128, 156,
];

/// 源 `Tile::solid[id]`。
pub fn is_solid(id: u8) -> bool {
    !NON_SOLID_IDS.contains(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn air_is_not_solid() {
        // 源 Tile.cpp:52 的 `bool Tile::solid[] = {false};` 让 solid[0] 保持 false
        assert!(!is_solid(0), "空气必须非实心（否则树叶无法放置）");
    }

    #[test]
    fn water_and_lava_are_not_solid() {
        assert!(!is_solid(8), "water");
        assert!(!is_solid(9), "calmWater");
        assert!(!is_solid(10), "lava");
        assert!(!is_solid(11), "calmLava");
    }

    #[test]
    fn leaves_are_solid_per_source() {
        // LeafTile::isSolidRender() = !allowSame，allowSame 由构造参数 false 初始化 → true
        assert!(is_solid(18), "leaves 在源中是实心的");
    }

    #[test]
    fn common_blocks_are_solid() {
        assert!(is_solid(1), "rock");
        assert!(is_solid(2), "grass");
        assert!(is_solid(3), "dirt");
        assert!(is_solid(17), "treeTrunk");
    }

    #[test]
    fn plants_are_not_solid() {
        assert!(!is_solid(37), "flower");
        assert!(!is_solid(38), "rose");
        assert!(
            is_solid(31),
            "tallgrass 属于 TallGrass 而非 Bush，源中 solid=true"
        );
    }
}
