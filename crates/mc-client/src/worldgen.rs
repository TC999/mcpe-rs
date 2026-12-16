//! 世界生成到区块（源 world/level/levelgen/RandomLevelSource.cpp）。
//!
//! 源 getChunk：prepareHeights（高度场插值）→ buildSurfaces（地表材质）→
//! Feature 装饰（树/矿/洞，属后续卡，差异登记）。本模块把已有纯函数串起来，
//! 填出可玩的地形。

use mc_world::data_layer::{CHUNK_WIDTH, LEVEL_HEIGHT};
use mc_world::level::Level;
use mc_world::level_source::TerrainGenerator;

/// 生成以 (0,0) 为中心、半径 radius 的区块。
pub fn generate_chunks(level: &mut Level, seed: i64, radius: i32) {
    let mut gen = TerrainGenerator::new(seed);
    let biome_source = mc_world::biome_source::BiomeSource::new(seed);

    for cx in -radius..=radius {
        for cz in -radius..=radius {
            // 源 getChunk 的 random.setSeed(xOffs*341872712 + zOffs*132899541)
            let surf_seed = i64::from(cx) * 341_872_712 + i64::from(cz) * 132_899_541;
            let (temps, downs, biomes) = biome_source.get_biome_block(cx * 16, cz * 16, 16, 16);

            let buffer = gen.get_heights(cx * 16, 0, cz * 16, 2, 17, 2, &temps, &downs);
            let mut blocks = vec![0u8; (CHUNK_WIDTH * CHUNK_WIDTH * LEVEL_HEIGHT) as usize];
            gen.prepare_heights(&mut blocks, &buffer, &temps);
            gen.set_random_seed(surf_seed);
            gen.build_surfaces(cx, cz, &mut blocks, &biomes);

            let chunk = level.ensure_chunk(cx, cz);
            chunk.data.blocks = blocks;
        }
    }
}

/// 某列最高的非空气方块的 y（源 Level::getHeightmap）。
pub fn surface_y(level: &Level, x: i32, z: i32) -> f32 {
    for y in (0..LEVEL_HEIGHT).rev() {
        if level.get_tile(x, y, z) != 0 {
            return y as f32;
        }
    }
    0.0
}
