//! 方块纹理索引表（源 world/level/tile/Tile.cpp:161-268 initTiles 的 tex 参数 +
//! 各 Tile 子类的 getTexture(face[, data]) / getTexture(level,x,y,z,face) 覆写）。
//!
//! 源 `Tile::getTexture` 返回图集索引（低 4 位 = 列，高 4 位 = 行）。
//!
//! - `tile_texture(id)`：源 `tex` 字段（图标/无面信息时的回退）；
//! - `tile_texture_face(id, data, face)`：源 `getTexture(face, data)` 覆写
//!   （face: 0=DOWN,1=UP,2=NORTH,3=SOUTH,4=WEST,5=EAST）；需要邻居/世界的
//!   覆写（草顶雪、门 composite 等）由 `WorldRender::get_texture` 补齐。
//!
//! 校正记录（PORT-CLIENT-141）：26 床 39→134、60 农田 86→87、89 发光石 122→105、
//! 96 活板门 4→84、98 石砖平滑 24→54、61/62 熔炉 44→45、64/71 门 5→97/98、
//! 补 24/44/51/53/59/83/103/105/108/109/112/114/128/155/156/245/246/247/248/249/253/254。

/// 源 `Tile::tex`（`getTexture(face)` 的表底值，不含面/数据覆写）。
pub fn tile_texture(tile_id: u8) -> i32 {
    match tile_id {
        1 => 1,         // rock StoneTile(1,1)
        2 => 3,         // grass GrassTile(2)：tex=3（侧面；顶/底见 tile_texture_face）
        3 => 2,         // dirt DirtTile(3,2)
        4 => 16,        // stoneBrick Tile(4,16)
        5 => 4,         // wood Tile(5,4)
        6 => 15,        // sapling Sapling(6,15)
        7 => 17,        // unbreakable Tile(7,17)
        8 | 9 => 205,   // water LiquidTile：12*16+13
        10 | 11 => 237, // lava LiquidTile：14*16+13
        12 => 18,       // sand HeavyTile(12,18)
        13 => 19,       // gravel GravelTile(13,19)
        14 => 32,       // goldOre OreTile(14,32)
        15 => 33,       // ironOre OreTile(15,33)
        16 => 34,       // coalOre OreTile(16,34)
        17 => 20,       // treeTrunk TreeTile(17)：tex=20
        18 => 52,       // leaves LeafTile(18, 4+3*16)
        20 => 49,       // glass GlassTile(20,49)
        21 => 160,      // lapisOre OreTile(21, 10*16)
        22 => 144,      // lapisBlock Tile(22, 9*16)
        24 => 192,      // sandStone MultiTexture[0] = 0+16*12
        26 => 134,      // bed BedTile：6+8*16
        30 => 11,       // web WebTile(30,11)
        31 => 39,       // tallgrass TallGrass(31, 2*16+7)
        35 => 64,       // cloth ClothTile：4*16
        37 => 13,       // flower Bush(37,13)
        38 => 12,       // rose Bush(38,12)
        39 => 29,       // mushroom1 Mushroom(39, 13+16)
        40 => 28,       // mushroom2 Mushroom(40, 12+16)
        41 => 23,       // goldBlock MetalTile(41, 39-16)
        42 => 22,       // ironBlock MetalTile(42, 38-16)
        44 => 6,        // stoneSlabHalf StoneSlabTile(44)：Tile(id,6,...)
        45 => 7,        // redBrick Tile(45,7)
        46 => 8,        // tnt TntTile(46,8)
        47 => 35,       // bookshelf BookshelfTile(47,35)
        48 => 36,       // mossStone Tile(48,36)
        49 => 37,       // obsidian ObsidianTile(49,37)
        50 => 80,       // torch TorchTile(50, 5*16)
        51 => 31,       // fire FireTile(51, 1*16+15)
        53 => 4,        // stairs_wood StairTile(53, wood) → base.tex
        54 => 26,       // chest ChestTile：10+16
        56 => 50,       // emeraldOre OreTile(56, 16*3+2)
        57 => 24,       // emeraldBlock MetalTile(57, 40-16)
        58 => 59,       // workBench WorkbenchTile：11+3*16
        59 => 88,       // crops CropTile(59, 8+5*16)
        60 => 87,       // farmland FarmTile：7+5*16
        61 | 62 => 45,  // furnace FurnaceTile：13+2*16
        63 => 4,        // sign SignTile：tex=4
        64 => 97,       // door_wood DoorTile：1+6*16
        65 => 83,       // ladder LadderTile(65, 3+5*16)
        67 => 16,       // stairs_stone StairTile(67, stoneBrick) → base.tex
        68 => 4,        // wallSign SignTile：tex=4
        71 => 98,       // door_iron DoorTile：1+6*16+1
        73 => 51,       // redstoneOre：16*3+3
        74 => 51,       // redstoneOre_lit：16*3+3
        78 => 66,       // topSnow：16*4+2
        79 => 67,       // ice：16*4+3
        80 => 66,       // snow：16*4+2
        81 => 70,       // cactus：16*4+6
        82 => 72,       // clay：16*4+8
        83 => 73,       // reed ReedTile(83, 16*4+9)
        85 => 4,        // fence FenceTile(85,4)
        87 => 103,      // netherrack：7+6*16
        89 => 105,      // lightGem：9+16*6
        96 => 84,       // trapdoor TrapDoorTile：4+5*16
        98 => 54,       // stoneBrickSmooth MultiTexture[0] = 6+16*3
        102 => 49,      // thinGlass ThinFenceTile(102, 1+3*16, 4+9*16)
        103 => 136,     // melon MelonTile TEX = 8+8*16
        105 => 111,     // melonStem StemTile：15+6*16
        107 => 4,       // fenceGate FenceGateTile(107,4)
        108 => 7,       // stairs_brick StairTile(108, redBrick) → 7
        109 => 54,      // stairs_stoneBrickSmooth StairTile(109, stoneBrickSmooth)
        112 => 224,     // netherBrick Tile(112, 0+14*16)
        114 => 224,     // stairs_netherBricks → netherBrick
        128 => 192,     // stairs_sandStone → sandStone
        155 => 212,     // quartzBlock QuartzBlockTile：4+13*16
        156 => 212,     // stairs_quartz → quartzBlock
        245 => 45,      // stonecutterBench StonecutterTile：13+2*16
        246 => 218,     // glowingObsidian ObsidianTile(246, 10+13*16, true)
        247 => 234,     // netherReactor NetherReactor(247, 10+14*16)
        248 => 252,     // info_updateGame1 Tile(248,252)
        249 => 253,     // info_updateGame2 Tile(249,253)
        253 => 3,       // grass_carried CarriedTile(253, 3, 12*16+12)
        254 => 235,     // leaves_carried LeafTile(254, 11+14*16)
        _ => 0,
    }
}

/// 源 `Direction::RELATIVE_DIRECTION_FACING[direction][face]`（Direction.cpp:26-52）：
/// 方向值 0=south / 1=west / 2=north / 3=east；face 0..5 = DOWN/UP/NORTH/SOUTH/WEST/EAST。
pub const RELATIVE_DIRECTION_FACING: [[u8; 6]; 4] = [
    [0, 1, 3, 2, 5, 4], // south
    [0, 1, 5, 4, 2, 3], // west
    [0, 1, 2, 3, 5, 4], // north
    [0, 1, 4, 5, 3, 2], // east
];

/// 源 `Tile::getTexture(face, data)` 覆写（face 0=DOWN,1=UP,2=NORTH,3=SOUTH,4=WEST,5=EAST）。
///
/// 仅覆盖「只依赖 face/data」的覆写；依赖邻居/世界的（草顶雪、门 composite）由
/// 调用方（`WorldRender::get_texture`）先行处理。
pub fn tile_texture_face(tile_id: u8, data: i32, face: u8) -> i32 {
    let face = face as i32;
    match tile_id {
        // GrassTile::getTexture(face, data)：顶 0 / 底 2 / 侧 3
        2 => match face {
            1 => 0,
            0 => 2,
            _ => 3,
        },
        // Sapling::getTexture(face, data)（Sapling.h:45-56）
        6 => match data & 3 {
            1 => 15 + 16 * 3,
            2 => 15 + 16 * 4,
            _ => 15,
        },
        // TreeTile::getTexture(face, data)（TreeTile.h:60-66）
        17 => match face {
            0 | 1 => 21,
            _ => match data {
                1 => 4 + 7 * 16,
                2 => 5 + 7 * 16,
                _ => 20,
            },
        },
        // LeafTile::getTexture(face, data)（LeafTile.h:183-189）
        18 => {
            if (data & 3) == 1 {
                52 + 5 * 16
            } else {
                52
            }
        }
        // SandStoneTile::getTexture(face, data)（SandStoneTile.h:26-35）
        24 => {
            if face == 1 || (face == 0 && data > 0) {
                11 * 16
            } else if face == 0 {
                13 * 16
            } else {
                match data {
                    1 => 5 + 16 * 14,
                    2 => 6 + 16 * 14,
                    _ => 16 * 12,
                }
            }
        }
        // BedTile::getTexture(face, data)（BedTile.cpp:92-119）
        26 => {
            if face == 0 {
                return 4; // Tile::wood->tex
            }
            let direction = (data & 3) as usize;
            let tile_facing = RELATIVE_DIRECTION_FACING[direction][face as usize];
            const TEX: i32 = 134;
            if (data & 8) != 0 {
                // 头件
                if tile_facing == 2 {
                    TEX + 2 + 16
                } else if tile_facing == 4 || tile_facing == 5 {
                    TEX + 1 + 16
                } else {
                    TEX + 1
                }
            } else if tile_facing == 3 {
                TEX - 1 + 16
            } else if tile_facing == 4 || tile_facing == 5 {
                TEX + 16
            } else {
                TEX
            }
        }
        // TallGrass::getTexture(face, data)（TallGrass.cpp:11-16）
        31 => match data {
            1 => 39,
            3 => 39 + 16 + 1,
            0 => 39 + 16,
            _ => 39,
        },
        // ClothTile::getTexture(face, data)（ClothTile.h:22-32）
        35 => {
            if data == 0 {
                64
            } else {
                let d = (!data) & 0xf;
                (7 * 16 + 1) + ((d & 8) >> 3) + ((d & 7) * 16)
            }
        }
        // 半砖 StoneSlabTile::getTexture(face, data)（StoneSlabTile.cpp:51-73）
        44 => {
            let data = data & 7;
            match data {
                0 => {
                    if face <= 1 {
                        6
                    } else {
                        5
                    }
                }
                1 => {
                    if face == 0 {
                        13 * 16
                    } else if face == 1 {
                        11 * 16
                    } else {
                        12 * 16
                    }
                }
                2 => 4,
                3 => 16,
                4 => 7,
                5 => 54, // stoneBrickSmooth.tex
                _ => 6,
            }
        }
        // BookshelfTile::getTexture(face)（BookshelfTile.h）
        47 => {
            if face <= 1 {
                4
            } else {
                35
            }
        }
        // ChestTile::getTexture(level,x,y,z,face)（ChestTile.cpp）：lockDir = data
        54 => {
            if face == 1 || face == 0 {
                25
            } else if face == data {
                27
            } else {
                26
            }
        }
        // WorkbenchTile::getTexture(face)（WorkbenchTile.h:20-25）
        58 => match face {
            1 => 59 - 16,
            0 => 4,
            2 | 4 => 59 + 1,
            _ => 59,
        },
        // CropTile::getTexture(face, data)（CropTile.cpp:77-85）：tex 88 + data（<0 → 7）
        59 => {
            let d = if data < 0 { 7 } else { data };
            88 + d
        }
        // FarmTile::getTexture(face, data)（FarmTile.h:41-46）
        60 => {
            if face == 1 {
                if data > 0 {
                    86
                } else {
                    87
                }
            } else {
                2
            }
        }
        // FurnaceTile::getTexture(level,x,y,z,face)（FurnaceTile.cpp:42-51）
        61 | 62 => {
            if face == 1 || face == 0 {
                45 + 17
            } else if face != data {
                45
            } else if tile_id == 62 {
                45 + 16
            } else {
                45 - 1
            }
        }
        // CactusTile::getTexture(face)（CactusTile.h:51-56）
        81 => match face {
            1 => 69,
            0 => 71,
            _ => 70,
        },
        // MelonTile::getTexture(face)（MelonTile.cpp）
        103 => {
            if face == 1 || face == 0 {
                9 + 8 * 16
            } else {
                8 + 8 * 16
            }
        }
        // StemTile::getTexture(face, data)（StemTile.cpp:105-107）：恒 tex=111
        105 => 111,
        // StoneBrickSmooth MultiTextureTile::getTexture(face, data)（MultiTextureTile.h）
        98 => match data {
            1 => 4 + 16 * 6,
            2 => 5 + 16 * 6,
            _ => 6 + 16 * 3,
        },
        // QuartzBlockTile::getTexture(face, data)（QuartzBlockTile.h:27-51）
        155 => {
            if face == 1 || face == 0 {
                match data {
                    1 => 6 + 12 * 16,
                    2 => 5 + 12 * 16,
                    _ => {
                        if face == 0 {
                            3 + 13 * 16
                        } else {
                            4 + 12 * 16
                        }
                    }
                }
            } else {
                match data {
                    1 => 6 + 13 * 16,
                    2 => 5 + 13 * 16,
                    _ => 4 + 13 * 16,
                }
            }
        }
        // LiquidTile::getTexture(face)（LiquidTile.h:23-30）：顶/底 tex，侧面 tex+1
        8..=11 => {
            let tex = tile_texture(tile_id);
            if face == 0 || face == 1 {
                tex
            } else {
                tex + 1
            }
        }
        // 其余方块：源 Tile::getTexture(face,data) 默认返回 tex
        _ => tile_texture(tile_id),
    }
}

/// 源 `Tile::getRenderLayer()`：0=OPAQUE 1=ALPHATEST 2=BLEND。
///
/// 对齐源覆写（PORT-CLIENT-141）：
/// - 水 8/9 BLEND；岩浆 10/11 OPAQUE（LiquidTile::getRenderLayer）；
/// - 床 26 / 门 64·71 / 仙人掌 81 / 活板门 96 / 茎 105 / 火把 50 / 玻璃 20 / 薄栅栏 102 等 ALPHATEST；
/// - 冰 79 / 顶层雪 78 OPAQUE（源无覆写）。
pub fn render_layer(tile_id: u8) -> u8 {
    match tile_id {
        // 液体：水 BLEND，岩浆 OPAQUE（LiquidTile::getRenderLayer）
        8 | 9 => 2,
        // 树叶在本版 isSolidRender=true → OPAQUE（LeafTile::getRenderLayer）
        // 玻璃 / 蛛网 / 植物 / 火把 / 告示牌 / 作物 / 甘蔗 / 楼梯 / 门 / 床 / 仙人掌 / 活板门 / 薄栅栏等 ALPHATEST
        6 | 20 | 26 | 30 | 31 | 37 | 38 | 39 | 40 | 50 | 51 | 59 | 63 | 64 | 65 | 68 | 71 | 81
        | 83 | 96 | 102 | 105 => 1,
        _ => 0,
    }
}

/// 源 `Tile::isSolidRender()`（渲染实心，用于面剔除）。
///
/// 非实心（覆写返回 false 的类）：空气、Bush/植物(6,31,37,38,39,40,83,105)、液体(8..11)、
/// 玻璃(20)、床(26)、蛛网(30)、半砖(44)、火把(50)、火(51)、箱子(54)、农田(60)、告示牌(63,68)、
/// 门(64,71)、梯子(65)、楼梯(53,67,108,109,114,128,156)、顶层雪(78)、仙人掌(81)、栅栏(85)、
/// 活板门(96)、薄栅栏(102)、栅栏门(107)。树叶(18) 本版 `!allowSame`=true → 实心（OPAQUE）。
pub fn is_solid_render(tile_id: u8) -> bool {
    !matches!(
        tile_id,
        0 | 6
            | 8
            | 9
            | 10
            | 11
            | 20
            | 26
            | 30
            | 31
            | 37
            | 38
            | 39
            | 40
            | 44
            | 50
            | 51
            | 53
            | 54
            | 60
            | 63
            | 64
            | 65
            | 67
            | 68
            | 71
            | 78
            | 81
            | 83
            | 85
            | 96
            | 102
            | 105
            | 107
            | 108
            | 109
            | 114
            | 128
            | 156
    )
}
#[cfg(test)]
mod tests {
    use super::*;

    /// 源 initTiles 校正值（PORT-CLIENT-141）。
    #[test]
    fn tile_texture_matches_source_init_tiles() {
        let cases = [
            (1u8, 1),
            (2, 3),
            (17, 20),
            (24, 192),
            (26, 134),
            (44, 6),
            (47, 35),
            (51, 31),
            (53, 4),
            (54, 26),
            (58, 59),
            (59, 88),
            (60, 87),
            (61, 45),
            (62, 45),
            (64, 97),
            (71, 98),
            (83, 73),
            (89, 105),
            (96, 84),
            (98, 54),
            (103, 136),
            (105, 111),
            (112, 224),
            (128, 192),
            (155, 212),
            (245, 45),
            (246, 218),
            (247, 234),
        ];
        for (id, tex) in cases {
            assert_eq!(tile_texture(id), tex, "tile {id}");
        }
    }

    #[test]
    fn grass_face_textures_match_source() {
        assert_eq!(tile_texture_face(2, 0, 0), 2, "底面 dirt");
        assert_eq!(tile_texture_face(2, 0, 1), 0, "顶面 grass_top");
        assert_eq!(tile_texture_face(2, 0, 2), 3, "侧面 grass_side");
    }

    #[test]
    fn multi_face_tiles_match_source() {
        // TreeTile（TreeTile.h:60-66）
        assert_eq!(tile_texture_face(17, 0, 1), 21);
        assert_eq!(tile_texture_face(17, 0, 2), 20);
        assert_eq!(tile_texture_face(17, 1, 2), 4 + 7 * 16);
        assert_eq!(tile_texture_face(17, 2, 2), 5 + 7 * 16);
        // LeafTile（LeafTile.h:183-189）
        assert_eq!(tile_texture_face(18, 1, 2), 52 + 5 * 16);
        assert_eq!(tile_texture_face(18, 0, 2), 52);
        // LiquidTile：顶/底 tex，侧面 tex+1
        assert_eq!(tile_texture_face(8, 0, 1), 205);
        assert_eq!(tile_texture_face(8, 0, 2), 206);
        assert_eq!(tile_texture_face(10, 0, 1), 237);
        assert_eq!(tile_texture_face(10, 0, 5), 238);
        // FarmTile：干 87 / 湿 86，其余面 dirt 2
        assert_eq!(tile_texture_face(60, 0, 1), 87);
        assert_eq!(tile_texture_face(60, 7, 1), 86);
        assert_eq!(tile_texture_face(60, 0, 2), 2);
        // ClothTile：data=1 → ~1&0xf=14 → 113+1+96
        assert_eq!(tile_texture_face(35, 0, 2), 64);
        assert_eq!(tile_texture_face(35, 1, 2), 210);
        // 半砖（StoneSlabTile.cpp:51-73）：石半砖 顶/底 6、侧 5
        assert_eq!(tile_texture_face(44, 0, 1), 6);
        assert_eq!(tile_texture_face(44, 0, 2), 5);
        // 液体渲染层/岩浆不透明
        assert_eq!(render_layer(9), 2, "水 BLEND");
        assert_eq!(render_layer(10), 0, "岩浆 OPAQUE");
        assert_eq!(render_layer(26), 1, "床 ALPHATEST");
        assert_eq!(render_layer(18), 0, "树叶 OPAQUE");
    }

    #[test]
    fn solid_render_matches_source_overrides() {
        for id in [
            0u8, 6, 8, 9, 10, 11, 20, 26, 30, 31, 37, 38, 39, 40, 44, 50, 51, 53, 54, 60, 63, 64,
            65, 67, 68, 71, 78, 81, 83, 85, 96, 102, 105, 107, 108, 109, 114, 128, 156,
        ] {
            assert!(!is_solid_render(id), "tile {id} 应非渲染实心");
        }
        for id in [
            1u8, 2, 3, 4, 18, 24, 35, 45, 46, 48, 49, 61, 79, 80, 98, 155,
        ] {
            assert!(is_solid_render(id), "tile {id} 应渲染实心");
        }
    }
}
