//! 区块装饰（源 RandomLevelSource::postProcess，RandomLevelSource.cpp:219-482）。
//!
//! 把已移植的 Feature 按源顺序与随机数消耗规则串起来：
//! 黏土 → 矿脉（土/砂砾/煤/铁/金/红石/绿宝石/青金石）→ 树 → 花/蘑菇 → 甘蔗 → 仙人掌 →
//! 涌泉（水/岩浆）→ 顶层雪。MobSpawner 属后续卡（差异登记）。

use crate::biome::{choose_tree, BiomeKind, TreeKind};
use crate::feature::{
    BirchFeature, CactusFeature, ClayFeature, FlowerFeature, OreFeature, PineFeature, ReedsFeature,
    SpringFeature, SpruceFeature, TreeFeature,
};
use crate::level::{can_see_sky, heightmap, tile_material, Level};
use crate::tile_table::tile_id::*;
use mc_core::random::Random;

/// 源 postProcess 的随机种子处理（:230-233）。
pub fn post_process_random(seed: i64, cx: i32, cz: i32) -> Random {
    let mut random = Random::new(seed);
    let x_scale = random.next_int() / 2 * 2 + 1;
    let z_scale = random.next_int() / 2 * 2 + 1;
    random
        .set_seed((i64::from(cx) * i64::from(x_scale) + i64::from(cz) * i64::from(z_scale)) ^ seed);
    random
}

/// 源 RandomLevelSource::postProcess 的 Feature 放置序列（不含 MobSpawner 与顶层雪）。
///
/// `forest_noise` 为 `TerrainGenerator.forestNoise.getValue(xo*0.5, zo*0.5)`。
pub fn decorate_chunk(
    level: &mut Level,
    seed: i64,
    cx: i32,
    cz: i32,
    biome: BiomeKind,
    forest_noise: f32,
    random: &mut Random,
) {
    let xo = cx * 16;
    let zo = cz * 16;

    // ---- 黏土 10 次 ----
    for _ in 0..10 {
        let x = xo + random.next_int_bounded(16);
        let y = random.next_int_bounded(128);
        let z = zo + random.next_int_bounded(16);
        ClayFeature::new(32).place(level, random, x, y, z);
    }

    // ---- 矿脉 ----
    let ore = |level: &mut Level, random: &mut Random, tile: u8, count: i32, n: i32, ymax: i32| {
        for _ in 0..n {
            let x = xo + random.next_int_bounded(16);
            let y = random.next_int_bounded(ymax);
            let z = zo + random.next_int_bounded(16);
            OreFeature::new(tile, count).place(level, random, x, y, z);
        }
    };
    ore(level, random, DIRT, 32, 20, 128);
    ore(level, random, GRAVEL, 32, 10, 128);
    ore(level, random, 16, 16, 20, 128); // coalOre
    ore(level, random, 15, 8, 20, 64); // ironOre
    ore(level, random, 14, 8, 2, 32); // goldOre
    ore(level, random, 73, 7, 8, 16); // redStoneOre
    ore(level, random, 56, 7, 1, 16); // emeraldOre
    for _ in 0..1 {
        let x = xo + random.next_int_bounded(16);
        let y = random.next_int_bounded(16) + random.next_int_bounded(16);
        let z = zo + random.next_int_bounded(16);
        OreFeature::new(21, 6).place(level, random, x, y, z); // lapisOre
    }

    // ---- 树（:339-367）----
    let o_for = ((forest_noise / 8.0 + random.next_float() * 4.0 + 4.0) / 3.0) as i32;
    let mut forests = 0;
    if random.next_int_bounded(10) == 0 {
        forests += 1;
    }
    match biome {
        BiomeKind::Forest => forests += o_for + 2,
        BiomeKind::RainForest => forests += o_for + 2,
        BiomeKind::SeasonalForest => forests += o_for + 1,
        BiomeKind::Taiga => forests += o_for + 1,
        BiomeKind::Desert | BiomeKind::Tundra | BiomeKind::Plains => forests -= 20,
        _ => {}
    }
    for _ in 0..forests {
        let x = xo + random.next_int_bounded(16) + 8;
        let z = zo + random.next_int_bounded(16) + 8;
        let y = heightmap(level, x, z);
        match choose_tree(biome, random) {
            TreeKind::Tree => TreeFeature::default().place(level, random, x, y, z),
            TreeKind::Birch => BirchFeature.place(level, random, x, y, z),
            TreeKind::Pine => PineFeature.place(level, random, x, y, z),
            TreeKind::Spruce => SpruceFeature.place(level, random, x, y, z),
        };
    }

    // ---- 花/蘑菇（:369-399）----
    for _ in 0..2 {
        let x = xo + random.next_int_bounded(16) + 8;
        let y = random.next_int_bounded(128);
        let z = zo + random.next_int_bounded(16) + 8;
        FlowerFeature::new(37).place(level, random, x, y, z);
    }
    if random.next_int_bounded(2) == 0 {
        let x = xo + random.next_int_bounded(16) + 8;
        let y = random.next_int_bounded(128);
        let z = zo + random.next_int_bounded(16) + 8;
        FlowerFeature::new(38).place(level, random, x, y, z);
    }
    if random.next_int_bounded(4) == 0 {
        let x = xo + random.next_int_bounded(16) + 8;
        let y = random.next_int_bounded(128);
        let z = zo + random.next_int_bounded(16) + 8;
        FlowerFeature::new(39).place(level, random, x, y, z);
    }
    if random.next_int_bounded(8) == 0 {
        let x = xo + random.next_int_bounded(16) + 8;
        let y = random.next_int_bounded(128);
        let z = zo + random.next_int_bounded(16) + 8;
        FlowerFeature::new(40).place(level, random, x, y, z);
    }

    // ---- 甘蔗 10 次（:411-417）----
    for _ in 0..10 {
        let x = xo + random.next_int_bounded(16) + 8;
        let y = random.next_int_bounded(128);
        let z = zo + random.next_int_bounded(16) + 8;
        ReedsFeature.place(level, random, x, y, z);
    }

    // ---- 仙人掌（:427-437）----
    let cacti = if biome == BiomeKind::Desert { 5 } else { 0 };
    for _ in 0..cacti {
        let x = xo + random.next_int_bounded(16) + 8;
        let y = random.next_int_bounded(128);
        let z = zo + random.next_int_bounded(16) + 8;
        CactusFeature.place(level, random, x, y, z);
    }

    // ---- 涌泉（:439-453）----
    for _ in 0..50 {
        let x = xo + random.next_int_bounded(16) + 8;
        let y_cap = random.next_int_bounded(120) + 8;
        let y = random.next_int_bounded(y_cap);
        let z = zo + random.next_int_bounded(16) + 8;
        SpringFeature::new(8).place(level, random, x, y, z);
    }
    for _ in 0..20 {
        let x = xo + random.next_int_bounded(16) + 8;
        let a = random.next_int_bounded(112) + 8;
        let b = random.next_int_bounded(a) + 8;
        let y = random.next_int_bounded(b);
        let z = zo + random.next_int_bounded(16) + 8;
        SpringFeature::new(10).place(level, random, x, y, z);
    }
    // 源 :455-456：生物群系初始生物（MobSpawner::postProcessSpawnMobs）
    crate::mob_spawner::post_process_spawn_mobs(level, biome, xo + 8, zo + 8, 16, 16, random);
    let _ = seed;
}

/// 源 postProcess 尾部的顶层雪（:458-472）。
///
/// `temperatures` 是 `getBiomeBlock(xo+8, zo+8, 16, 16)` 的温度数组。
pub fn place_top_snow(level: &mut Level, xo: i32, zo: i32, temperatures: &[f32]) {
    const SNOW_CUTOFF: f32 = 0.5;
    const SNOW_SCALE: f32 = 0.3;
    for x in (xo + 8)..(xo + 8 + 16) {
        for z in (zo + 8)..(zo + 8 + 16) {
            let xp = x - (xo + 8);
            let zp = z - (zo + 8);
            let y = heightmap(level, x, z);
            let temp = temperatures[(xp * 16 + zp) as usize] - (y - 64) as f32 / 64.0 * SNOW_SCALE;
            if temp < SNOW_CUTOFF
                && y > 0
                && y < 128
                && level.get_tile(x, y, z) == 0
                && tile_material(level, x, y - 1, z).blocks_motion()
                && tile_material(level, x, y - 1, z) != crate::material::materials::ICE
            {
                level.set_tile(x, y, z, 78); // topSnow
            }
        }
    }
}

/// 供测试：确认装饰后某列地表仍有方块。
pub fn column_has_block(level: &Level, x: i32, z: i32) -> bool {
    (0..128).any(|y| level.get_tile(x, y, z) != 0)
}
/// 供测试：地表 y。
pub fn surface_y_of(level: &Level, x: i32, z: i32) -> i32 {
    heightmap(level, x, z)
}
/// 未使用但保留：can_see_sky 转发（Feature 判定复用）。
pub fn sky_visible(level: &Level, x: i32, y: i32, z: i32) -> bool {
    can_see_sky(level, x, y, z)
}
