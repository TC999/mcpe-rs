//! 世界生成到区块（源 world/level/levelgen/RandomLevelSource.cpp）。
//!
//! 源 getChunk：prepareHeights（高度场插值）→ buildSurfaces（地表材质）→
//! Feature 装饰（RandomLevelSource::postProcess）已接入（PORT-WORLD-045）。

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

            // 源 postProcess：装饰（树/矿/花/甘蔗/仙人掌/涌泉）+ 顶层雪
            decorate(level, seed, cx, cz, &gen, &biome_source);
        }
    }

    // 光照初始化（源 LevelChunk::recalcHeightmap + lightGaps + Level::updateLights）：
    // 1) 每区块算高度图 + 自上而下填天空光；2) lightGaps 仅排队高度差列的天空光更新；
    // 3) 有发光方块的区块排队方块光更新；4) 统一 BFS 直到队列空。
    for cx in -radius..=radius {
        for cz in -radius..=radius {
            level.recalc_heightmap_chunk(cx, cz);
        }
    }
    for cx in -radius..=radius {
        for cz in -radius..=radius {
            level.queue_light_gaps(cx, cz);
            if level.chunk_has_light_source(cx, cz) {
                level.update_light(
                    mc_world::lighting::LightLayer::Block,
                    cx * 16,
                    0,
                    cz * 16,
                    cx * 16 + 15,
                    127,
                    cz * 16 + 15,
                    false,
                );
            }
        }
    }
    while level.update_lights() {}
}

/// 源 RandomLevelSource::postProcess 的装饰阶段。
fn decorate(
    level: &mut Level,
    seed: i64,
    cx: i32,
    cz: i32,
    gen: &TerrainGenerator,
    biome_source: &mc_world::biome_source::BiomeSource,
) {
    let xo = cx * 16;
    let zo = cz * 16;
    // 源 :227 biome = level->getBiomeSource()->getBiome(xo + 16, zo + 16)
    let (temps, downs, _) = biome_source.get_biome_block(xo + 16, zo + 16, 1, 1);
    let biome = mc_world::biome::classify(temps[0], downs[0]);
    let forest_noise = gen.forest_noise_value(xo as f32 * 0.5, zo as f32 * 0.5);
    let mut random = mc_world::levelgen::post_process_random(seed, cx, cz);
    mc_world::levelgen::decorate_chunk(level, seed, cx, cz, biome, forest_noise, &mut random);

    // 顶层雪：getBiomeBlock(xo+8, zo+8, 16, 16) 的温度数组
    let (temperatures, _, _) = biome_source.get_biome_block(xo + 8, zo + 8, 16, 16);
    mc_world::levelgen::place_top_snow(level, xo, zo, &temperatures);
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
