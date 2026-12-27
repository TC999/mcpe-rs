//! 世界生成到区块（源 `world/level/levelgen/RandomLevelSource.cpp` 与 `Minecraft::prepareLevel`）。
//!
//! 源 getChunk：prepareHeights（高度场插值）→ buildSurfaces（地表材质）→ Feature 装饰
//! （`RandomLevelSource::postProcess`，PORT-WORLD-045 已接入）。
//!
//! PORT-NET-104（ADR-002 阶段 4b-1）：本模块由 mc-client 下沉到 mc-world，供客户端单人世界
//! （`generate_chunks`，以原点为中心）与服务端 dedicated（`generate_world`，16×16 世界，
//! 源 `Minecraft::prepareLevel`）共用同一实现。

use crate::biome_source::BiomeSource;
use crate::data_layer::{CHUNK_WIDTH, LEVEL_HEIGHT};
use crate::level::Level;
use crate::level_source::TerrainGenerator;

/// 源 `CHUNK_CACHE_WIDTH`（`LevelConstants.h:6`）：世界为 16×16 区块（256×256 方块）。
pub const WORLD_CHUNKS: i32 = 16;

/// 生成以 (0,0) 为中心、半径 `radius` 的区块（客户端单人世界的既有入口）。
pub fn generate_chunks(level: &mut Level, seed: i64, radius: i32) {
    generate_chunk_region(
        level,
        seed,
        -radius,
        -radius,
        radius * 2 + 1,
        radius * 2 + 1,
        &mut |_| {},
    );
}

/// 线程化准备（源 `Minecraft::prepareLevel` 的 `progressStagePercentage = 100 * pp++ / Max`；PORT-NET-138）：
/// 逐区块生成时回报 `0..=100` 进度；光照/收尾阶段不回报（源 `getTile` 触发 chunk 生成并更新光照后才有下一次百分比）。
pub fn generate_chunks_with_progress(
    level: &mut Level,
    seed: i64,
    radius: i32,
    progress: &mut dyn FnMut(i32),
) {
    generate_chunk_region(
        level,
        seed,
        -radius,
        -radius,
        radius * 2 + 1,
        radius * 2 + 1,
        progress,
    );
}

/// 服务端世界生成（源 `Minecraft::prepareLevel` 的 16×16 区块循环）：cx,cz ∈ 0..`WORLD_CHUNKS`。
pub fn generate_world(level: &mut Level, seed: i64) {
    generate_chunk_region(level, seed, 0, 0, WORLD_CHUNKS, WORLD_CHUNKS, &mut |_| {});
}

/// 生成区域 `[cx0, cx0+n) × [cz0, cz0+m)` 的区块：地形 → 装饰 → 高度图 → 光照。
///
/// 差异登记（PORT-WORLD-045 既有）：源 `prepareLevel` 逐 chunk 懒加载并即时光照；本实现先全部
/// 地形/装饰，再统一 heightmap / light gaps / light BFS（与 mc-client 既有实现一致）。
fn generate_chunk_region(
    level: &mut Level,
    seed: i64,
    cx0: i32,
    cz0: i32,
    n: i32,
    m: i32,
    progress: &mut dyn FnMut(i32),
) {
    let mut gen = TerrainGenerator::new(seed);
    let biome_source = BiomeSource::new(seed);
    let max = n * m;
    let mut pp = 0i32;

    for cx in cx0..cx0 + n {
        for cz in cz0..cz0 + m {
            // 源 `prepareLevel`：`progressStagePercentage = 100 * pp++ / Max`（Minecraft.cpp:376）
            progress(100 * pp / max.max(1));
            pp += 1;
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
    for cx in cx0..cx0 + n {
        for cz in cz0..cz0 + m {
            level.recalc_heightmap_chunk(cx, cz);
        }
    }
    for cx in cx0..cx0 + n {
        for cz in cz0..cz0 + m {
            level.queue_light_gaps(cx, cz);
            if level.chunk_has_light_source(cx, cz) {
                level.update_light(
                    crate::lighting::LightLayer::Block,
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
    biome_source: &BiomeSource,
) {
    let xo = cx * 16;
    let zo = cz * 16;
    // 源 :227 biome = level->getBiomeSource()->getBiome(xo + 16, zo + 16)
    let (temps, downs, _) = biome_source.get_biome_block(xo + 16, zo + 16, 1, 1);
    let biome = crate::biome::classify(temps[0], downs[0]);
    let forest_noise = gen.forest_noise_value(xo as f32 * 0.5, zo as f32 * 0.5);
    let mut random = crate::levelgen::post_process_random(seed, cx, cz);
    crate::levelgen::decorate_chunk(level, seed, cx, cz, biome, forest_noise, &mut random);

    // 顶层雪：getBiomeBlock(xo+8, zo+8, 16, 16) 的温度数组
    let (temperatures, _, _) = biome_source.get_biome_block(xo + 8, zo + 8, 16, 16);
    crate::levelgen::place_top_snow(level, xo, zo, &temperatures);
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
