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
    (2, materials::DIRT, 0.6, 3.0, -1, 0),
    (3, materials::DIRT, 0.5, 2.5, -1, 0),
    (4, materials::STONE, 2.0, 30.0, -1, 0),
    (5, materials::WOOD, 2.0, 15.0, -1, 0),
    (6, materials::PLANT, 0.0, 0.0, -1, 0),
    (7, materials::STONE, -1.0, 18000000.0, -1, 0),
    (8, materials::WATER, 100.0, 500.0, 3, 0),
    (9, materials::WATER, 100.0, 500.0, 3, 0),
    (10, materials::LAVA, 0.0, 0.0, 255, 15),
    (11, materials::LAVA, 100.0, 500.0, 255, 15),
    (12, materials::SAND, 0.5, 2.5, -1, 0),
    (13, materials::SAND, 0.6, 3.0, -1, 0),
    (14, materials::STONE, 3.0, 15.0, -1, 0),
    (15, materials::STONE, 3.0, 15.0, -1, 0),
    (16, materials::STONE, 3.0, 15.0, -1, 0),
    (17, materials::WOOD, 2.0, 10.0, -1, 0),
    (18, materials::LEAVES, 0.2, 1.0, 1, 0),
    (20, materials::GLASS, 0.3, 1.5, -1, 0),
    (21, materials::STONE, 3.0, 15.0, -1, 0),
    (22, materials::STONE, 3.0, 15.0, -1, 0),
    (24, materials::STONE, 0.8, 4.0, -1, 0),
    (26, materials::CLOTH, 0.2, 1.0, -1, 0),
    (30, materials::WEB, 4.0, 20.0, 1, 0),
    (31, materials::REPLACEABLE_PLANT, 0.0, 0.0, -1, 0),
    (35, materials::CLOTH, 0.8, 4.0, -1, 0),
    (37, materials::PLANT, 0.0, 0.0, -1, 0),
    (38, materials::PLANT, 0.0, 0.0, -1, 0),
    (39, materials::PLANT, 0.0, 0.0, -1, 1),
    (40, materials::PLANT, 0.0, 0.0, -1, 0),
    (41, materials::METAL, 3.0, 30.0, -1, 0),
    (42, materials::METAL, 5.0, 30.0, -1, 0),
    (43, materials::STONE, 2.0, 30.0, -1, 0),
    (44, materials::STONE, 2.0, 30.0, -1, 0),
    (45, materials::STONE, 2.0, 30.0, -1, 0),
    (46, materials::EXPLOSIVE, 0.0, 0.0, -1, 0),
    (47, materials::WOOD, 1.5, 7.5, -1, 0),
    (48, materials::STONE, 2.0, 30.0, -1, 0),
    (49, materials::STONE, 10.0, 6000.0, -1, 0),
    (50, materials::DECORATION, 0.0, 0.0, -1, 14),
    (51, materials::FIRE, 0.0, 0.0, -1, 15),
    (53, materials::WOOD, 0.0, 0.0, -1, 0),
    (54, materials::WOOD, 2.5, 12.5, -1, 0),
    (56, materials::STONE, 3.0, 15.0, -1, 0),
    (57, materials::METAL, 5.0, 30.0, -1, 0),
    (58, materials::WOOD, 2.5, 12.5, -1, 0),
    (59, materials::PLANT, 0.0, 0.0, -1, 0),
    (60, materials::DIRT, 0.6, 3.0, -1, 0),
    (61, materials::STONE, 3.5, 17.5, -1, 0),
    (62, materials::STONE, 3.5, 17.5, -1, 13),
    (63, materials::WOOD, 1.0, 5.0, -1, 0),
    (64, materials::WOOD, 3.0, 15.0, -1, 0),
    (65, materials::DECORATION, 0.4, 2.0, -1, 0),
    (67, materials::STONE, 0.0, 0.0, -1, 0),
    (68, materials::WOOD, 1.0, 5.0, -1, 0),
    (71, materials::METAL, 5.0, 25.0, -1, 0),
    (73, materials::STONE, 3.0, 15.0, -1, 0),
    (74, materials::STONE, 3.0, 15.0, -1, 9),
    (78, materials::TOP_SNOW, 0.1, 0.5, -1, 0),
    (79, materials::ICE, 0.5, 2.5, 3, 0),
    (80, materials::SNOW, 0.2, 1.0, -1, 0),
    (81, materials::CACTUS, 0.4, 2.0, -1, 0),
    (82, materials::CLAY, 0.6, 3.0, -1, 0),
    (83, materials::PLANT, 0.0, 0.0, -1, 0),
    (85, materials::WOOD, 2.0, 15.0, -1, 0),
    (87, materials::STONE, 0.4, 2.0, -1, 0),
    (89, materials::GLASS, 0.3, 1.5, -1, 15),
    (95, materials::STONE, -1.0, 18000000.0, -1, 0),
    (96, materials::WOOD, 3.0, 15.0, -1, 0),
    (98, materials::STONE, 1.5, 30.0, -1, 0),
    (102, materials::GLASS, 0.3, 1.5, -1, 0),
    (103, materials::VEGETABLE, 1.0, 5.0, -1, 0),
    (105, materials::PLANT, 0.0, 0.0, -1, 0),
    (107, materials::WOOD, 2.0, 15.0, -1, 0),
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
    (253, materials::DIRT, 0.0, 0.0, -1, 0),
    (254, materials::LEAVES, 0.2, 1.0, 1, 0),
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

/// 源 `Tile::descriptionId`（`Tile::setDescriptionId` 写入：`"tile." + name`）。
///
/// 未调用 `setDescriptionId` 的方块（95、255）为空串（`Tile.h:386` 默认构造）。
pub static TILE_DESC_IDS: [(u8, &str); 89] = [
    (1, "tile.stone"),
    (2, "tile.grass"),
    (3, "tile.dirt"),
    (4, "tile.stonebrick"),
    (5, "tile.wood"),
    (6, "tile.sapling"),
    (7, "tile.bedrock"),
    (8, "tile.water"),
    (9, "tile.water"),
    (10, "tile.lava"),
    (11, "tile.lava"),
    (12, "tile.sand"),
    (13, "tile.gravel"),
    (14, "tile.oreGold"),
    (15, "tile.oreIron"),
    (16, "tile.oreCoal"),
    (17, "tile.log"),
    (18, "tile.leaves"),
    (20, "tile.glass"),
    (21, "tile.oreLapis"),
    (22, "tile.blockLapis"),
    (24, "tile.sandStone"),
    (26, "tile.bed"),
    (30, "tile.web"),
    (31, "tile.tallgrass"),
    (35, "tile.cloth"),
    (37, "tile.flower"),
    (38, "tile.rose"),
    (39, "tile.mushroom"),
    (40, "tile.mushroom"),
    (41, "tile.blockGold"),
    (42, "tile.blockIron"),
    (43, "tile.stoneSlab"),
    (44, "tile.stoneSlab"),
    (45, "tile.brick"),
    (46, "tile.tnt"),
    (47, "tile.bookshelf"),
    (48, "tile.stoneMoss"),
    (49, "tile.obsidian"),
    (50, "tile.torch"),
    (51, "tile.fire"),
    (53, "tile.stairsWood"),
    (54, "tile.chest"),
    (56, "tile.oreDiamond"),
    (57, "tile.blockDiamond"),
    (58, "tile.workbench"),
    (59, "tile.crops"),
    (60, "tile.farmland"),
    (61, "tile.furnace"),
    (62, "tile.furnace"),
    (63, "tile.sign"),
    (64, "tile.doorWood"),
    (65, "tile.ladder"),
    (67, "tile.stairsStone"),
    (68, "tile.sign"),
    (71, "tile.doorIron"),
    (73, "tile.oreRedstone"),
    (74, "tile.oreRedstone"),
    (78, "tile.snow"),
    (79, "tile.ice"),
    (80, "tile.snow"),
    (81, "tile.cactus"),
    (82, "tile.clay"),
    (83, "tile.reeds"),
    (85, "tile.fence"),
    (87, "tile.hellrock"),
    (89, "tile.lightgem"),
    (95, ""),
    (96, "tile.trapdoor"),
    (98, "tile.stonebricksmooth"),
    (102, "tile.thinGlass"),
    (103, "tile.melon"),
    (105, "tile.pumpkinStem"),
    (107, "tile.fenceGate"),
    (108, "tile.stairsBrick"),
    (109, "tile.stairsStoneBrickSmooth"),
    (112, "tile.netherBrick"),
    (114, "tile.stairsNetherBrick"),
    (128, "tile.stairsSandStone"),
    (155, "tile.quartzBlock"),
    (156, "tile.stairsQuartz"),
    (245, "tile.stonecutter"),
    (246, "tile.glowingobsidian"),
    (247, "tile.netherreactor"),
    (248, "tile.info_update"),
    (249, "tile.info_update"),
    (253, "tile.grass"),
    (254, "tile.leaves"),
    (255, ""),
];

/// 源 `Tile::getDescriptionId()`（`Tile.cpp:664-667`）：返回 `descriptionId`。
pub fn tile_description_id(id: u8) -> &'static str {
    TILE_DESC_IDS
        .iter()
        .find(|t| t.0 == id)
        .map(|t| t.1)
        .unwrap_or("")
}

/// 非实心方块 ID（源 `Tile::solid[id] = false`）。
///
/// 由各子类覆写 `isSolidRender()` 返回 false 决定。
///
/// **注意**：ID **0（空气）** 必须包含。源 `Tile.cpp:52` 的
/// `bool Tile::solid[] = {false};` 让整个数组零初始化，而 `initTiles` 中
/// id=0 没有方块实例，故 `solid[0]` **保持 false**。
pub const NON_SOLID_IDS: [u8; 27] = [
    0, 8, 9, 10, 11, 30, 37, 38, 50, 51, 53, 60, 63, 65, 67, 68, 78, 81, 83, 85, 102, 107, 108,
    109, 114, 128, 156,
];

/// 源 `Tile::solid[id]`。
pub fn is_solid(id: u8) -> bool {
    !NON_SOLID_IDS.contains(&id)
}

/// 源 `Tile::transformToValidBlockId(int blockId)`（Tile.cpp:311-313）：以 (0,0,0) 调四参版。
pub fn transform_to_valid_block_id_origin(block_id: i32) -> i32 {
    transform_to_valid_block_id(block_id, 0, 0, 0)
}

/// 源 `Tile::transformToValidBlockId(int blockId, int x, int y, int z)`（Tile.cpp:315-319）：
/// `blockId != 0 && Tile::tiles[blockId] == NULL` 时按 `(x+y+z)&1` 替换为
/// `info_updateGame1`(248) / `info_updateGame2`(249)。越界 id（源为 OOB/UB）按无效处理。
pub fn transform_to_valid_block_id(block_id: i32, x: i32, y: i32, z: i32) -> i32 {
    if block_id != 0 {
        let valid = (0..=255).contains(&block_id) && tile(block_id as u8).is_some();
        if !valid {
            return if ((x + y + z) & 1) == 1 { 248 } else { 249 };
        }
    }
    block_id
}
