//! MobSpawner 测试（PORT-WORLD-047）。
//!
//! 对拍基准：MobSpawner.cpp:175-242、MobCategory.cpp:9-45、Biome.cpp:35-60,214-231。

use mc_core::random::Random;
use mc_world::biome::BiomeKind;
use mc_world::entity::mob::kinds::mob_types;
use mc_world::level::Level;
use mc_world::mob_spawner::{
    biome_mobs, create_mob, get_random_item, get_random_pos_within, is_spawn_position_ok,
    post_process_spawn_mobs, total_weight, MobCategoryKind, CREATURE, DEFAULT_TOTAL_ENEMY_WEIGHT,
    MONSTER, WATER_CREATURE,
};

fn flat_world() -> Level {
    let mut level = Level::new();
    let chunk = level.ensure_chunk(0, 0);
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..64 {
                chunk.data.blocks[((x << 11) | (z << 7) | y) as usize] = 1;
            }
            chunk.data.blocks[((x << 11) | (z << 7) | 63) as usize] = 2;
        }
    }
    level.recalc_heightmap_chunk(0, 0);
    level
}

#[test]
fn category_tables_match_source() {
    assert_eq!(MONSTER.max_instances_per_level, 20);
    assert_eq!(CREATURE.max_instances_per_level, 15);
    assert_eq!(WATER_CREATURE.max_instances_per_level, 10);
    assert_ne!(
        MONSTER.is_friendly, CREATURE.is_friendly,
        "怪物敌对、生物友好"
    );
    assert_eq!(CREATURE.spawn_material, mc_world::material::materials::AIR);
    let total_enemy = DEFAULT_TOTAL_ENEMY_WEIGHT;
    assert_eq!(total_enemy, 30);
    assert_eq!(
        total_weight(&biome_mobs(BiomeKind::Forest, MobCategoryKind::Monster)),
        30
    );
    assert_eq!(
        total_weight(&biome_mobs(BiomeKind::Forest, MobCategoryKind::Creature)),
        40
    );
}

#[test]
fn desert_has_no_friendlies_but_enemies() {
    assert!(biome_mobs(BiomeKind::Desert, MobCategoryKind::Creature).is_empty());
    assert!(biome_mobs(BiomeKind::IceDesert, MobCategoryKind::Creature).is_empty());
    assert!(!biome_mobs(BiomeKind::Desert, MobCategoryKind::Monster).is_empty());
    assert!(!biome_mobs(BiomeKind::Forest, MobCategoryKind::Creature).is_empty());
}

#[test]
fn weighted_random_respects_weights() {
    let items = biome_mobs(BiomeKind::Forest, MobCategoryKind::Creature);
    // 权重 12/10/10/8：nextInt(40) 0..11 → Sheep 等
    let mut random = Random::new(0);
    let mut counts = std::collections::BTreeMap::new();
    for _ in 0..400 {
        let picked = get_random_item(&mut random, &items).unwrap();
        *counts.entry(picked.mob_class_id).or_insert(0) += 1;
    }
    // 各类型都应被抽到，且 sheep（权重最大）多于 cow（权重最小）
    assert_eq!(counts.len(), 4, "四种生物都被抽到");
    assert!(
        counts[&mc_world::entity::mob::kinds::mob_types::SHEEP]
            > counts[&mc_world::entity::mob::kinds::mob_types::COW]
    );
}

#[test]
fn spawn_position_ok_on_ground_only() {
    let level = flat_world();
    // y=64：脚下是 grass(63)，自身与头顶空气 → ok
    assert!(is_spawn_position_ok(&level, &CREATURE, 8, 64, 8));
    // 自身在石头里 → false
    assert!(!is_spawn_position_ok(&level, &CREATURE, 8, 60, 8));
    // 悬空（下方无实心）→ false
    assert!(!is_spawn_position_ok(&level, &CREATURE, 8, 70, 8));
    // 水面（水材质）对非水生类别 → false
    let mut wet = flat_world();
    wet.set_tile_no_update(8, 64, 8, 9);
    assert!(
        !is_spawn_position_ok(&wet, &CREATURE, 8, 64, 8),
        "水中不刷陆地生物"
    );
    assert!(
        is_spawn_position_ok(&wet, &WATER_CREATURE, 8, 64, 8),
        "水生物可刷在水中"
    );
}

#[test]
fn random_pos_within_chunk() {
    let level = flat_world();
    let mut rng = Random::new(1);
    for _ in 0..50 {
        let (x, y, z) = get_random_pos_within(&level, 16, 32, &mut rng);
        assert!((16..32).contains(&x));
        assert!((0..128).contains(&y));
        assert!((32..48).contains(&z));
    }
}

#[test]
fn create_mob_maps_types() {
    let counter = mc_world::entity::EntityIdCounter::new();
    let mut rng = Random::new(2);
    for (type_id, expect) in [
        (mob_types::PIG, mob_types::PIG),
        (mob_types::ZOMBIE, mob_types::ZOMBIE),
        (mob_types::SKELETON, mob_types::SKELETON),
        (mob_types::SPIDER, mob_types::SPIDER),
        (mob_types::COW, mob_types::COW),
        (mob_types::CHICKEN, mob_types::CHICKEN),
        (mob_types::SHEEP, mob_types::SHEEP),
        (mob_types::PIG_ZOMBIE, mob_types::PIG_ZOMBIE),
    ] {
        let mob = create_mob(type_id, &counter, &mut rng).unwrap();
        assert_eq!(mob.entity.entity_type, expect);
    }
    // Creeper 未移植（源 Creeper.cpp 实为 Spider）→ None
    assert!(create_mob(mob_types::CREEPER, &counter, &mut rng).is_none());
}

#[test]
fn post_process_spawns_friendlies_in_forest() {
    let mut level = flat_world();
    // seed=7 时首次 nextFloat() < 0.08 命中（postProcess 的 while 概率门）
    let mut rng = Random::new(7);
    let n = post_process_spawn_mobs(&mut level, BiomeKind::Forest, 0, 0, 16, 16, &mut rng);
    assert!(n > 0, "森林应生成初始生物（实际 {n}）");
    assert_eq!(level.mobs.len(), n);
    for m in &level.mobs {
        let t = m.entity.entity_type;
        assert!(
            matches!(
                t,
                mob_types::CHICKEN | mob_types::COW | mob_types::PIG | mob_types::SHEEP
            ),
            "只生成友好的生物（实际 {t}）"
        );
    }
}

#[test]
fn desert_post_process_spawns_nothing() {
    let mut level = flat_world();
    let mut rng = Random::new(12345);
    let n = post_process_spawn_mobs(&mut level, BiomeKind::Desert, 0, 0, 16, 16, &mut rng);
    assert_eq!(n, 0);
    assert!(level.mobs.is_empty());
}

#[test]
fn level_mob_helpers() {
    let mut level = flat_world();
    assert!(level.is_solid_blocking_tile(8, 63, 8));
    assert!(!level.is_solid_blocking_tile(8, 64, 8));
    assert_eq!(level.get_top_solid_block(8, 8), 64);
    let counter = mc_world::entity::EntityIdCounter::new();
    let mut rng = Random::new(3);
    let mob = create_mob(mob_types::PIG, &counter, &mut rng).unwrap();
    level.add_mob(mob);
    assert_eq!(level.count_instance_of_type(mob_types::PIG), 1);
    assert_eq!(level.count_instance_of_type(mob_types::ZOMBIE), 0);
}

// ---------- 变异测试 ----------

#[test]
fn mutation_desert_creature_list_is_empty() {
    assert!(biome_mobs(BiomeKind::Desert, MobCategoryKind::Creature).is_empty());
    assert!(biome_mobs(BiomeKind::Plains, MobCategoryKind::Creature).len() == 4);
}

#[test]
fn mutation_spawn_requires_air_above() {
    let mut level = flat_world();
    // 头顶放实心方块 → 不可生成
    level.set_tile_no_update(8, 65, 8, 1);
    assert!(!is_spawn_position_ok(&level, &CREATURE, 8, 64, 8));
}

#[test]
fn mutation_water_category_uses_liquid() {
    let mut level = flat_world();
    level.set_tile_no_update(8, 64, 8, 8);
    assert!(is_spawn_position_ok(&level, &WATER_CREATURE, 8, 64, 8));
    assert!(
        !is_spawn_position_ok(&level, &WATER_CREATURE, 8, 65, 8),
        "非液体不可刷水生物"
    );
}

/// PORT-NET-098：`MobSpawner::finalizeMobSettings`（MobSpawner.cpp:244-263）：仅 Sheep 随机颜色。
#[test]
fn finalize_mob_settings_colors_only_sheep() {
    use mc_world::entity::mob::kinds::{sheep_get_color, spawn_pig, spawn_sheep};
    use mc_world::entity::EntityIdCounter;
    use mc_world::mob_spawner::finalize_mob_settings;
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(5);
    let mut sheep = spawn_sheep(&counter, &mut rng);
    let mut r2 = Random::new(7);
    let expect = sheep_get_color(&mut r2);
    finalize_mob_settings(&mut sheep, &mut Random::new(7));
    assert_eq!(sheep.sheep_color(), expect);
    assert!(!sheep.sheep_is_sheared());
    // 非羊：不消费随机、不改字段
    let mut pig = spawn_pig(&counter, &mut rng);
    let mut probe = Random::new(7);
    let _ = pig.entity.entity_type;
    let mut r3 = Random::new(7);
    finalize_mob_settings(&mut pig, &mut r3);
    assert_eq!(
        r3.next_int_bounded(100),
        probe.next_int_bounded(100),
        "非羊不消费随机"
    );
}
