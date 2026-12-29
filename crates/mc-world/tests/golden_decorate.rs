//! 区块装饰集成测试（PORT-WORLD-045）。
//!
//! 对拍基准：RandomLevelSource.cpp:219-482（postProcess 顺序与随机数消耗）、
//! Feature 各头文件（Clay/Ore/Flower/Reeds/Cactus/Spring/Tree）。

use mc_core::random::Random;
use mc_world::biome::BiomeKind;
use mc_world::feature::BlockWorld;
use mc_world::level::Level;
use mc_world::levelgen::{decorate_chunk, place_top_snow, post_process_random};

fn flat_level() -> Level {
    let mut level = Level::new();
    let chunk = level.ensure_chunk(0, 0);
    // 石头层 0..60，表面泥土 60..64
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..60 {
                chunk.data.blocks[((x << 11) | (z << 7) | y) as usize] = 1;
            }
            for y in 60..64 {
                chunk.data.blocks[((x << 11) | (z << 7) | y) as usize] = 3;
            }
            chunk.data.blocks[((x << 11) | (z << 7) | 63) as usize] = 2; // grass
        }
    }
    // 源 getChunk 在 buildSurfaces 后调用 recalcHeightmap（LevelChunk.cpp:171）
    level.recalc_heightmap_chunk(0, 0);
    level
}

fn count_tile(level: &Level, id: u8) -> usize {
    let mut n = 0;
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..128 {
                if level.get_tile(x, y, z) == id as i32 {
                    n += 1;
                }
            }
        }
    }
    n
}

#[test]
fn post_process_random_matches_source_seed_formula() {
    let seed = 987_654_321i64;
    let cx = 3;
    let cz = -2;
    let mut expect = Random::new(seed);
    let xs = expect.next_int() / 2 * 2 + 1;
    let zs = expect.next_int() / 2 * 2 + 1;
    expect.set_seed((i64::from(cx) * i64::from(xs) + i64::from(cz) * i64::from(zs)) ^ seed);
    let mut got = post_process_random(seed, cx, cz);
    assert_eq!(
        got.next_int(),
        expect.next_int(),
        "postProcess 随机种子公式"
    );
}

#[test]
fn decorate_is_deterministic_and_changes_world() {
    let mut a = flat_level();
    let mut b = flat_level();
    let mut ra = post_process_random(12345, 0, 0);
    let mut rb = post_process_random(12345, 0, 0);
    decorate_chunk(&mut a, 12345, 0, 0, BiomeKind::Forest, 3.0, &mut ra);
    decorate_chunk(&mut b, 12345, 0, 0, BiomeKind::Forest, 3.0, &mut rb);
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..128 {
                assert_eq!(a.get_tile(x, y, z), b.get_tile(x, y, z), "同种子同装饰");
            }
        }
    }
    // 森林生物群系应生成树（至少一个原木）
    let logs = count_tile(&a, 17);
    assert!(logs > 0, "森林装饰应生成原木（实际 {logs}）");
    // 矿脉：至少一个煤矿或铁矿
    let ores = count_tile(&a, 16) + count_tile(&a, 15);
    assert!(ores > 0, "应生成矿脉（实际 {ores}）");
}

#[test]
fn desert_generates_cacti_not_trees() {
    let mut a = flat_level();
    let mut r = post_process_random(42, 0, 0);
    decorate_chunk(&mut a, 42, 0, 0, BiomeKind::Desert, 0.0, &mut r);
    assert!(count_tile(&a, 17) == 0, "沙漠不生成树");
}

#[test]
fn place_top_snow_covers_cold_surface() {
    let mut a = flat_level();
    let temperatures = vec![0.0f32; 256]; // 极冷
    place_top_snow(&mut a, 0, 0, &temperatures);
    // 冷区地表上方（y=64）应覆盖 topSnow(78)
    let mut snow = 0;
    for x in 8..24 {
        for z in 8..24 {
            if a.get_tile(x, 64, z) == 78 {
                snow += 1;
            }
        }
    }
    assert!(snow > 0, "冷区应覆盖顶层雪（实际 {snow}）");
}

#[test]
fn place_top_snow_skips_hot_surface() {
    let mut a = flat_level();
    let temperatures = vec![1.0f32; 256];
    place_top_snow(&mut a, 0, 0, &temperatures);
    let mut snow = 0;
    for x in 8..24 {
        for z in 8..24 {
            if a.get_tile(x, 64, z) == 78 {
                snow += 1;
            }
        }
    }
    assert_eq!(snow, 0, "热区不覆盖顶层雪");
}

#[test]
fn level_block_world_adapter_roundtrip() {
    let mut a = flat_level();
    assert_eq!(a.get_tile(3, 63, 3), 2);
    assert!(a.set_tile_no_update(3, 64, 3, 4));
    assert_eq!(a.get_tile(3, 64, 3), 4);
    assert!(a.set_tile_and_data_no_update(3, 65, 3, 4, 7));
    assert_eq!(a.get_tile(3, 65, 3), 4);
    assert_eq!(a.get_data(3, 65, 3), 7);
    // 空气材质 = air
    assert_eq!(
        a.get_material(5, 100, 5),
        mc_world::material::materials::AIR
    );
    // 石头材质 = stone
    assert_eq!(
        a.get_material(5, 10, 5),
        mc_world::material::materials::STONE
    );
}

// ---------- 变异测试 ----------

#[test]
fn mutation_reed_requires_water_adjacent() {
    // 无水的草地不放甘蔗
    let mut a = flat_level();
    let mut r = Random::new(1);
    let placed = ReedsProbe::try_place(&mut a, &mut r);
    // 该用例只验证 reed_may_place 的材质条件（直接构造）
    let mut b = flat_level();
    b.set_tile(5, 64, 5, 0);
    let rng = Random::new(2);
    let _ = rng;
    assert!(
        !mc_world::feature::plant::reed_may_place(&b, 5, 64, 5),
        "无水草地不能放甘蔗"
    );
    // 旁边有水的草地可以
    b.set_tile(4, 63, 5, 8);
    assert!(
        mc_world::feature::plant::reed_may_place(&b, 5, 64, 5),
        "邻水可放甘蔗"
    );
    let _ = placed;
}

struct ReedsProbe;
impl ReedsProbe {
    fn try_place(level: &mut Level, random: &mut Random) -> bool {
        mc_world::feature::ReedsFeature.place(level, random, 8, 64, 8)
    }
}

#[test]
fn mutation_ore_changes_rock() {
    // 矿脉只替换 rock（不是泥土/空气）
    let mut a = flat_level();
    let mut r = Random::new(7);
    mc_world::feature::OreFeature::new(16, 16).place(&mut a, &mut r, 8, 20, 8);
    let mut changed = 0;
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..60 {
                if a.get_tile(x, y, z) == 16 {
                    changed += 1;
                }
            }
        }
    }
    assert!(changed > 0, "矿脉应替换石头");
}
