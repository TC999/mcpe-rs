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
