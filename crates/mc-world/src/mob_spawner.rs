//! MobSpawner（源 world/level/MobSpawner.cpp:28-284 + MobCategory.cpp + Biome.cpp:35-60,214-230）。
//!
//! 范围：生物群系刷怪表 / 权重随机 / 生成位置判定 / 区块 postProcess 生物生成 /
//! 运行时 tick 的简化刷怪。完整 cluster 逻辑与静态测试 mob 缓存属后续卡（差异登记）。

use crate::biome::BiomeKind;
use crate::entity::mob::kinds::{self as k, mob_types};
use crate::entity::mob::Mob;
use crate::entity::EntityIdCounter;
use crate::level::Level;
use crate::material::{materials, Material};
use mc_core::random::Random;

/// 源 MobCategory（MobCategory.cpp:9-45）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobCategoryKind {
    Monster,
    Creature,
    WaterCreature,
}

/// 源 MobCategory 数据。
#[derive(Debug, Clone, Copy)]
pub struct MobCategory {
    pub kind: MobCategoryKind,
    pub base_class_id: i32,
    pub max_instances_per_chunk: i32,
    pub max_instances_per_level: i32,
    pub is_friendly: bool,
    pub spawn_material: Material,
}

/// 源 MobCategory::monster / creature / waterCreature（:9-38）。
pub const MONSTER: MobCategory = MobCategory {
    kind: MobCategoryKind::Monster,
    base_class_id: mob_types::BASE_ENEMY,
    max_instances_per_chunk: 10,
    max_instances_per_level: 20,
    is_friendly: false,
    spawn_material: materials::AIR,
};
pub const CREATURE: MobCategory = MobCategory {
    kind: MobCategoryKind::Creature,
    base_class_id: mob_types::BASE_CREATURE,
    max_instances_per_chunk: 10,
    max_instances_per_level: 15,
    is_friendly: true,
    spawn_material: materials::AIR,
};
pub const WATER_CREATURE: MobCategory = MobCategory {
    kind: MobCategoryKind::WaterCreature,
    base_class_id: mob_types::BASE_WATER_CREATURE,
    max_instances_per_chunk: 5,
    max_instances_per_level: 10,
    is_friendly: true,
    spawn_material: materials::WATER,
};

/// 源 MobCategory::values（:34-38）：monster → creature → waterCreature。
pub const CATEGORIES: [MobCategory; 3] = [MONSTER, CREATURE, WATER_CREATURE];

/// 源 Biome::MobSpawnerData（Biome.h:29-48）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MobSpawnerData {
    pub mob_class_id: i32,
    pub random_weight: i32,
    pub min_count: i32,
    pub max_count: i32,
}

/// 源 Biome 构造的默认表（Biome.cpp:35-43,49-56）。
pub const DEFAULT_FRIENDLIES: [MobSpawnerData; 4] = [
    MobSpawnerData {
        mob_class_id: mob_types::SHEEP,
        random_weight: 12,
        min_count: 2,
        max_count: 3,
    },
    MobSpawnerData {
        mob_class_id: mob_types::PIG,
        random_weight: 10,
        min_count: 1,
        max_count: 3,
    },
    MobSpawnerData {
        mob_class_id: mob_types::CHICKEN,
        random_weight: 10,
        min_count: 2,
        max_count: 4,
    },
    MobSpawnerData {
        mob_class_id: mob_types::COW,
        random_weight: 8,
        min_count: 2,
        max_count: 3,
    },
];
pub const DEFAULT_ENEMIES: [MobSpawnerData; 4] = [
    MobSpawnerData {
        mob_class_id: mob_types::SPIDER,
        random_weight: 8,
        min_count: 2,
        max_count: 3,
    },
    MobSpawnerData {
        mob_class_id: mob_types::ZOMBIE,
        random_weight: 12,
        min_count: 2,
        max_count: 4,
    },
    MobSpawnerData {
        mob_class_id: mob_types::SKELETON,
        random_weight: 6,
        min_count: 1,
        max_count: 3,
    },
    MobSpawnerData {
        mob_class_id: mob_types::CREEPER,
        random_weight: 4,
        min_count: 1,
        max_count: 1,
    },
];

/// 源 defaultTotalEnemyWeight（Biome.cpp:54-59）= 8+12+6+4 = 30。
pub const DEFAULT_TOTAL_ENEMY_WEIGHT: i32 = 30;

/// 源 Biome::getMobs（Biome.cpp:214-230）。
pub fn biome_mobs(biome: BiomeKind, kind: MobCategoryKind) -> Vec<MobSpawnerData> {
    match kind {
        MobCategoryKind::Monster => DEFAULT_ENEMIES.to_vec(),
        MobCategoryKind::Creature => match biome {
            // 源 desert/iceDesert: clearMobs(true, .., false) 清掉 friendlies（Biome.cpp:117,120）
            BiomeKind::Desert | BiomeKind::IceDesert => Vec::new(),
            _ => DEFAULT_FRIENDLIES.to_vec(),
        },
        MobCategoryKind::WaterCreature => Vec::new(),
    }
}

/// 源 Biome::getCreatureProbability（Biome.cpp:229-231）= 0.08。
pub const CREATURE_PROBABILITY: f32 = 0.08;

/// 源 WeighedRandom::getTotalWeight。
pub fn total_weight(items: &[MobSpawnerData]) -> i32 {
    items.iter().map(|i| i.random_weight).sum()
}

/// 源 WeighedRandom::getRandomItem（含 nextInt(totalWeight) 仅一次消耗）。
pub fn get_random_item<'a>(
    random: &mut Random,
    items: &'a [MobSpawnerData],
) -> Option<&'a MobSpawnerData> {
    let total = total_weight(items);
    if total <= 0 {
        return None;
    }
    let mut selection = random.next_int_bounded(total);
    for item in items {
        selection -= item.random_weight;
        if selection < 0 {
            return Some(item);
        }
    }
    None
}

/// 源 MobSpawner::isSpawnPositionOk（:236-242）。
pub fn is_spawn_position_ok(level: &Level, category: &MobCategory, x: i32, y: i32, z: i32) -> bool {
    if category.spawn_material == materials::WATER {
        level.get_material_at(x, y, z).is_liquid() && !level.is_solid_blocking_tile(x, y + 1, z)
    } else {
        level.is_solid_blocking_tile(x, y - 1, z)
            && !level.is_solid_blocking_tile(x, y, z)
            && !level.get_material_at(x, y, z).is_liquid()
            && !level.is_solid_blocking_tile(x, y + 1, z)
    }
}

/// 源 MobSpawner::getRandomPosWithin（:227-233）。
pub fn get_random_pos_within(
    level: &Level,
    xo: i32,
    zo: i32,
    random: &mut Random,
) -> (i32, i32, i32) {
    let x = xo + random.next_int_bounded(16);
    let y = random.next_int_bounded(128);
    let z = zo + random.next_int_bounded(16);
    let _ = level;
    (x, y, z)
}

/// 按 mobClassId 创建 Mob（源 MobFactory::CreateMob，MobFactory.h:14-48）。
pub fn create_mob(
    mob_class_id: i32,
    counter: &EntityIdCounter,
    random: &mut Random,
) -> Option<Mob> {
    // CREEPER 未移植数据（源 Creeper.cpp 实为 Spider，PORT-WORLD-039 登记）
    Some(match mob_class_id {
        mob_types::CHICKEN => k::spawn_chicken(counter, random),
        mob_types::COW => k::spawn_cow(counter, random),
        mob_types::PIG => k::spawn_pig(counter, random),
        mob_types::SHEEP => k::spawn_sheep(counter, random),
        mob_types::ZOMBIE => k::spawn_zombie(counter, random),
        mob_types::SKELETON => k::spawn_skeleton(counter, random),
        mob_types::SPIDER => k::spawn_spider(counter, random),
        mob_types::PIG_ZOMBIE => k::spawn_pig_zombie(counter, random),
        _ => return None,
    })
}

/// 源 `MobSpawner::finalizeMobSettings(Mob*, Level*, float xx, float yy, float zz)`（MobSpawner.cpp:244-263）：
/// `if (getEntityTypeId() == Sheep) ((Sheep*)mob)->setColor(Sheep::getSheepColor(&level->random)); makeBabyMob(mob, 0.5f);`
/// 差异：`makeBabyMob`（幼年 50%）未建模；`random` 参数等价 `level->random`。
pub fn finalize_mob_settings(mob: &mut crate::entity::mob::Mob, random: &mut Random) {
    if mob.entity.entity_type == crate::entity::mob::kinds::mob_types::SHEEP {
        mob.sheep_set_color(crate::entity::mob::kinds::sheep_get_color(random));
    }
}

/// 源 MobSpawner::postProcessSpawnMobs（:175-224）。返回生成数量。
///
/// 差异：源用 level->random 做权重选择，这里统一用传入 random（避免 Level 持随机状态）。
pub fn post_process_spawn_mobs(
    level: &mut Level,
    biome: BiomeKind,
    xo: i32,
    zo: i32,
    cell_width: i32,
    cell_height: i32,
    random: &mut Random,
) -> usize {
    let mobs = biome_mobs(biome, MobCategoryKind::Creature);
    if mobs.is_empty() {
        return 0;
    }
    let mut spawned = 0;
    while random.next_float() < CREATURE_PROBABILITY {
        let Some(typed) = get_random_item(random, &mobs).copied() else {
            break;
        };
        let count =
            typed.min_count + random.next_int_bounded(1 + typed.max_count - typed.min_count);
        let mut x = xo + random.next_int_bounded(cell_width);
        let mut z = zo + random.next_int_bounded(cell_height);
        let start_x = x;
        let start_z = z;
        for _ in 0..count {
            let mut success = false;
            for _attempt in 0..4 {
                if success {
                    break;
                }
                let y = level.get_top_solid_block(x, z);
                if is_spawn_position_ok(level, &CREATURE, x, y, z) {
                    let xx = x as f32 + 0.5;
                    let yy = y as f32;
                    let zz = z as f32 + 0.5;
                    let Some(mut mob) = create_mob(typed.mob_class_id, &level.counter, random)
                    else {
                        continue;
                    };
                    mob.entity
                        .move_to(xx, yy, zz, random.next_float() * 360.0, 0.0);
                    // 源 `addMob` → `addEntity` 后 `finalizeMobSettings`（羊随机颜色）
                    finalize_mob_settings(&mut mob, random);
                    level.add_mob(mob);
                    spawned += 1;
                    success = true;
                }
                x += random.next_int_bounded(5) - random.next_int_bounded(5);
                z += random.next_int_bounded(5) - random.next_int_bounded(5);
                while x < xo || x >= xo + cell_width || z < zo || z >= zo + cell_height {
                    x = start_x + random.next_int_bounded(5) - random.next_int_bounded(5);
                    z = start_z + random.next_int_bounded(5) - random.next_int_bounded(5);
                }
            }
        }
    }
    spawned
}

/// 源 MobSpawner::tick 的简化（:28-172）：按玩家所在区块周围刷怪。
///
/// 差异：省略 cluster/动物同类型上限/静态测试 mob 缓存；返回成功生成数。
pub fn tick_spawner(
    level: &mut Level,
    spawn_enemies: bool,
    spawn_mut: bool,
    random: &mut Random,
) -> usize {
    let _ = spawn_mut;
    if !spawn_enemies {
        return 0;
    }
    // 概略上限：怪物类别实例数以 maxInstancesPerLevel 为界（源 MobCategory 语义）
    if level.mobs.len() as i32 >= MONSTER.max_instances_per_level {
        return 0;
    }
    let player_pos: Vec<(f32, f32, f32)> = level
        .entities
        .iter()
        .filter(|p| !p.mob.entity.removed)
        .map(|p| (p.mob.entity.x, p.mob.entity.y, p.mob.entity.z))
        .collect();
    let spawn_pos = (8.0f32, 64.0f32, 8.0f32);
    let mut count = 0;
    for (px, pz) in player_pos.into_iter().map(|(x, _y, z)| (x, z)) {
        let pcx = mc_core::mth::floor(px / 16.0);
        let pcz = mc_core::mth::floor(pz / 16.0);
        for dx in -8..=8 {
            for dz in -8..=8 {
                let cx = pcx + dx;
                let cz = pcz + dz;
                if !(0..16).contains(&cx) || !(0..16).contains(&cz) {
                    continue;
                }
                let (x, y, z) = get_random_pos_within(level, cx * 16, cz * 16, random);
                if !is_spawn_position_ok(level, &MONSTER, x, y, z) {
                    continue;
                }
                let xx = x as f32 + 0.5;
                let yy = y as f32;
                let zz = z as f32 + 0.5;
                if level.get_nearest_player(xx, yy, zz, 24.0).is_some() {
                    continue;
                }
                let sp = (spawn_pos.0, spawn_pos.1, spawn_pos.2);
                let dxs = xx - sp.0;
                let dys = yy - sp.1;
                let dzs = zz - sp.2;
                if dxs * dxs + dys * dys + dzs * dzs < 24.0 * 24.0 {
                    continue;
                }
                let mobs = biome_mobs(BiomeKind::Forest, MobCategoryKind::Monster);
                let Some(typed) = get_random_item(random, &mobs).copied() else {
                    continue;
                };
                let mob_type_count = level.count_instance_of_type(typed.mob_class_id);
                let type_max =
                    (1.5f32 * typed.random_weight as f32 * MONSTER.max_instances_per_level as f32)
                        / DEFAULT_TOTAL_ENEMY_WEIGHT as f32;
                if mob_type_count >= type_max as i32 {
                    continue;
                }
                let Some(mut mob) = create_mob(typed.mob_class_id, &level.counter, random) else {
                    continue;
                };
                mob.entity
                    .move_to(xx, yy, zz, random.next_float() * 360.0, 0.0);
                level.add_mob(mob);
                count += 1;
            }
        }
    }
    let _ = spawn_mut;
    count
}
