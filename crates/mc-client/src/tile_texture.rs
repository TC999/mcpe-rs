//! 方块纹理索引表（源 world/level/tile/Tile.cpp:161-268 initTiles 的 tex 参数）。
//!
//! 源 `Tile::getTexture(face)` 返回图集索引（低 4 位 = 列，高 4 位 = 行）。
//! 本表只收录 initTiles 中显式给出 tex 的方块；未收录者返回 0（差异登记：
//! GrassTile/TreeTile 等多面纹理按单面近似）。

/// 源 `Tile::tex`（单值方块）。
pub fn tile_texture(tile_id: u8) -> i32 {
    match tile_id {
        1 => 1,         // rock StoneTile(1,1)
        2 => 3,         // grass GrassTile(2)：侧面 3（顶面 0 属多面纹理）
        3 => 2,         // dirt DirtTile(3,2)
        4 => 16,        // stoneBrick Tile(4,16)
        5 => 4,         // wood Tile(5,4)
        6 => 15,        // sapling Sapling(6,15)
        7 => 17,        // unbreakable Tile(7,17)
        8 | 9 => 205,   // water（液体动态纹理，源另有 UV 动画）
        10 | 11 => 237, // lava
        12 => 18,       // sand HeavyTile(12,18)
        13 => 19,       // gravel GravelTile(13,19)
        14 => 32,       // goldOre OreTile(14,32)
        15 => 33,       // ironOre OreTile(15,33)
        16 => 34,       // coalOre OreTile(16,34)
        17 => 20,       // treeTrunk TreeTile(17)：侧面 20
        18 => 52,       // leaves LeafTile(18, 4+3*16)
        20 => 49,       // glass GlassTile(20,49)
        21 => 160,      // lapisOre OreTile(21, 10*16)
        22 => 144,      // lapisBlock Tile(22, 9*16)
        26 => 39,       // bed BedTile(26)
        30 => 11,       // web WebTile(30,11)
        31 => 39,       // tallgrass TallGrass(31, 2*16+7)
        35 => 64,       // cloth ClothTile(35)
        37 => 13,       // flower Bush(37,13)
        38 => 12,       // rose Bush(38,12)
        39 => 29,       // mushroom1 Mushroom(39, 13+16)
        40 => 28,       // mushroom2 Mushroom(40, 12+16)
        41 => 23,       // goldBlock MetalTile(41, 39-16)
        42 => 22,       // ironBlock MetalTile(42, 38-16)
        45 => 7,        // redBrick Tile(45,7)
        46 => 8,        // tnt TntTile(46,8)
        47 => 35,       // bookshelf BookshelfTile(47,35)
        48 => 36,       // mossStone Tile(48,36)
        49 => 37,       // obsidian ObsidianTile(49,37)
        50 => 80,       // torch TorchTile(50, 5*16)
        54 => 26,       // chest ChestTile(54)
        56 => 50,       // emeraldOre OreTile(56, 16*3+2)
        57 => 24,       // emeraldBlock MetalTile(57, 40-16)
        58 => 59,       // workBench WorkbenchTile(58)
        60 => 86,       // farmland FarmTile(60)
        61 => 44,       // furnace FurnaceTile(61)
        62 => 44,       // furnace_lit FurnaceTile(62)
        63 => 4,        // sign SignTile(63)
        64 => 5,        // door_wood
        65 => 83,       // ladder
        67 => 16,       // stairs_stone
        73 => 51,       // redstoneOre
        74 => 51,       // redstoneOre_lit
        78 => 66,       // topSnow
        79 => 67,       // ice
        80 => 66,       // snow
        81 => 70,       // cactus
        82 => 72,       // clay
        83 => 73,       // reed
        85 => 4,        // fence
        87 => 103,      // netherrack
        89 => 122,      // lightGem (glowstone)
        96 => 4,        // trapdoor
        98 => 24,       // stoneBrick（stonebrick 变体）
        102 => 49,      // thinFence (glass pane)
        107 => 4,       // fenceGate
        _ => 0,
    }
}

/// 源 `Tile::getRenderLayer()`：0=OPAQUE 1=ALPHATEST 2=BLEND。
pub fn render_layer(tile_id: u8) -> u8 {
    match tile_id {
        // 液体 / 冰 / 床（半透明）
        8 | 9 | 10 | 11 | 26 | 79 => 2,
        // 树叶 / 玻璃 / 蛛网 / 植物 / 火把 / 告示牌 / 作物 / 甘蔗 / 楼梯等 alpha 层
        6 | 18 | 20 | 30 | 31 | 37 | 38 | 39 | 40 | 50 | 51 | 59 | 63 | 65 | 78 | 83 | 102 => 1,
        _ => 0,
    }
}

/// 源 `Tile::isSolidRender()`（渲染实心，用于面剔除）。
pub fn is_solid_render(tile_id: u8) -> bool {
    !matches!(
        tile_id,
        0 | 6
            | 8
            | 9
            | 10
            | 11
            | 18
            | 20
            | 26
            | 30
            | 31
            | 37
            | 38
            | 39
            | 40
            | 50
            | 51
            | 59
            | 63
            | 65
            | 78
            | 83
            | 102
    )
}
