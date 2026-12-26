//! Monster/Animal kinds golden 测试（PORT-WORLD-039）：构造覆写 + 行为 + 变异。

use mc_core::random::Random;
use mc_world::entity::mob::kinds::{
    mob_types, spawn_pig, spawn_zombie, ANIMAL_AMBIENT_INTERVAL, ANIMAL_FLEE_TICKS, FEATHER_ID,
    MONSTER_BASE_ATTACK_DAMAGE, PIG_BEHAVIOR, PORKCHOP_RAW_ID, ZOMBIE_BEHAVIOR,
};
use mc_world::entity::mob::{Mob, MobLevel};
use mc_world::entity::EntityIdCounter;

#[derive(Default)]
struct RecLevel {
    spawns: Vec<(i32, i32, i32)>,
}
impl MobLevel for RecLevel {
    fn spawn_at_location(&mut self, i: i32, c: i32, a: i32) {
        self.spawns.push((i, c, a));
    }
    fn award_kill_score(&mut self, _v: i32, _s: i32) {}
    fn broadcast_entity_event(&mut self, _id: i32, _e: i32) {}
    fn play_sound(&mut self, _n: &str) {}
    fn is_client_side(&self) -> bool {
        false
    }
}

fn spawn_pair_zombie() -> (Mob, Random) {
    let c = EntityIdCounter::new();
    let mut rng = Random::new(1);
    (spawn_zombie(&c, &mut rng), rng)
}

#[test]
fn mob_types_constants() {
    // EntityTypes.h:38-54
    assert_eq!(mob_types::BASE_ENEMY, 1);
    assert_eq!(mob_types::BASE_CREATURE, 2);
    assert_eq!(mob_types::CHICKEN, 10);
    assert_eq!(mob_types::COW, 11);
    assert_eq!(mob_types::PIG, 12);
    assert_eq!(mob_types::SHEEP, 13);
    assert_eq!(mob_types::ZOMBIE, 32);
    assert_eq!(mob_types::CREEPER, 33);
    assert_eq!(mob_types::SKELETON, 34);
    assert_eq!(mob_types::SPIDER, 35);
    assert_eq!(mob_types::PIG_ZOMBIE, 36);
}

#[test]
fn zombie_behavior_data() {
    // Zombie.cpp:15-123
    assert_eq!(ZOMBIE_BEHAVIOR.max_health, 12);
    assert_eq!(ZOMBIE_BEHAVIOR.run_speed, 0.5);
    assert_eq!(ZOMBIE_BEHAVIOR.attack_damage, 4);
    assert_eq!(ZOMBIE_BEHAVIOR.armor_bonus, 2);
    assert_eq!(ZOMBIE_BEHAVIOR.entity_type, mob_types::ZOMBIE);
    assert_eq!(ZOMBIE_BEHAVIOR.base_type, mob_types::BASE_ENEMY);
    assert_eq!(
        ZOMBIE_BEHAVIOR.death_loot, 0,
        "源 @todo 注释掉 rotten_flesh"
    );
    assert_eq!(ZOMBIE_BEHAVIOR.hurt_sound, "mob.zombiehurt");
    assert_eq!(ZOMBIE_BEHAVIOR.death_sound, "mob.zombiedeath");
    assert_eq!(ZOMBIE_BEHAVIOR.ambient_sound, Some("mob.zombie"));
}

#[test]
fn zombie_spawn_defaults() {
    let (z, _) = spawn_pair_zombie();
    assert_eq!(z.health, 12);
    assert_eq!(z.run_speed, 0.5);
    assert_eq!(z.attack_damage, 4);
    // Monster 基座默认 2 被 Zombie 覆盖为 4；Monster 默认常量对拍
    assert_eq!(MONSTER_BASE_ATTACK_DAMAGE, 2);
}

#[test]
fn zombie_armor_value_bonus() {
    let (z, _) = spawn_pair_zombie();
    // super 0 → 2
    assert_eq!(z.zombie_armor_value(0), 2);
    // super 18 → 20
    assert_eq!(z.zombie_armor_value(18), 20);
    // super 19 → 钳 20
    assert_eq!(z.zombie_armor_value(19), 20);
}

#[test]
fn zombie_feather_drop() {
    let (mut z, _rng) = spawn_pair_zombie();
    let mut level = RecLevel::default();
    // 概率判定 nextInt(4)==0：多 seed 跑出 true 分支
    let mut dropped = false;
    for seed in 0..20 {
        let mut r = Random::new(seed);
        if z.zombie_die_feather_drop(&mut level, &mut r) {
            dropped = true;
        }
    }
    assert!(dropped, "20 个 seed 应出现掉落");
    assert_eq!(FEATHER_ID, 288);
}

#[test]
fn zombie_sunlight_burn() {
    let (mut z, mut rng) = spawn_pair_zombie();
    // 奇数 tick + isDay + brightness>0.5 + canSeeSky → 概率判定（经注入 rng）
    let should = z.zombie_sunlight_check(true, false, 0.9, true, &mut rng);
    let _ = should;
    // brightness<=0.5 → false
    assert!(!z.zombie_sunlight_check(true, false, 0.3, true, &mut rng));
    // !canSeeSky → false
    assert!(!z.zombie_sunlight_check(true, false, 0.9, false, &mut rng));
    // 偶数 tick → false
    z.fire_check_tick = 2;
    assert!(!z.zombie_sunlight_check(true, false, 0.9, true, &mut rng));
}

#[test]
fn monster_peaceful_removal() {
    let (mut z, _) = spawn_pair_zombie();
    // PEACEFUL + 非客户端 → remove
    z.monster_tick_peaceful_removal(true, false);
    assert!(z.entity.removed);
    // 客户端 → 不移除
    let (mut z2, _) = spawn_pair_zombie();
    z2.monster_tick_peaceful_removal(true, true);
    assert!(!z2.entity.removed);
}

#[test]
fn monster_hurt_records_target() {
    let (mut z, mut rng) = spawn_pair_zombie();
    let mut level = RecLevel::default();
    // 受击成功 → attackTargetId=source、lastHurtBy（isMob）
    let (ok, target, last_by) = z.monster_hurt_record(1, Some(77), true, &mut level, &mut rng);
    assert!(ok);
    assert_eq!(target, 77);
    assert_eq!(last_by, 77);
    assert_eq!(z.health, 11); // 12-1
}

#[test]
fn pig_behavior_data() {
    // Pig.cpp:4-70
    assert_eq!(PIG_BEHAVIOR.max_health, 10);
    assert_eq!(PIG_BEHAVIOR.entity_type, mob_types::PIG);
    assert_eq!(PIG_BEHAVIOR.base_type, mob_types::BASE_CREATURE);
    assert_eq!(PIG_BEHAVIOR.death_loot, PORKCHOP_RAW_ID);
    assert_eq!(PORKCHOP_RAW_ID, 319);
    assert_eq!(PIG_BEHAVIOR.size, Some((0.9, 0.9)));
    assert_eq!(PIG_BEHAVIOR.hurt_sound, "mob.pig");
    assert_eq!(PIG_BEHAVIOR.death_sound, "mob.pigdeath");
}

#[test]
fn pig_spawn_defaults() {
    let c = EntityIdCounter::new();
    let mut rng = Random::new(2);
    let p = spawn_pig(&c, &mut rng);
    assert_eq!(p.health, 10);
    assert_eq!(p.entity.bb_width, 0.9);
    assert_eq!(p.entity.bb_height, 0.9);
}

#[test]
fn animal_hurt_flee() {
    let c = EntityIdCounter::new();
    let mut rng = Random::new(3);
    let mut p = spawn_pig(&c, &mut rng);
    p.animal_hurt_reset();
    assert_eq!(p.flee_time, ANIMAL_FLEE_TICKS);
    assert_eq!(p.flee_time, 60);
    assert_eq!(p.attack_target_id, 0);
    assert_eq!(p.in_love, 0);
    // Animal 环境音间隔 240
    assert_eq!(ANIMAL_AMBIENT_INTERVAL, 240);
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_zombie_max_health() {
    // 缺陷：Zombie maxHealth 12 写 10（Mob 基类）。
    let (z, _) = spawn_pair_zombie();
    assert_eq!(z.health, 12);
}

#[test]
fn mutation_armor_clamp_missing() {
    // 缺陷：armorValue 钳 20 漏。
    let (z, _) = spawn_pair_zombie();
    assert_eq!(z.zombie_armor_value(19), 20);
}

#[test]
fn mutation_feather_drop_id() {
    // 缺陷：feather 掉落 id 写 320（cooked pork）。
    assert_eq!(FEATHER_ID, 288);
}

#[test]
fn mutation_peaceful_removal_missing() {
    // 缺陷：PEACEFUL 移除漏。
    let (mut z, _) = spawn_pair_zombie();
    z.monster_tick_peaceful_removal(true, false);
    assert!(z.entity.removed);
}

#[test]
fn mutation_flee_time_wrong() {
    // 缺陷：Animal fleeTime 60 写 0。
    assert_eq!(ANIMAL_FLEE_TICKS, 60);
}

#[test]
fn mutation_porkchop_id_wrong() {
    // 缺陷：Pig 掉落 319 写 320（cooked）。
    assert_eq!(PIG_BEHAVIOR.death_loot, 319);
}

// ---- 批量子类测试（Skeleton/Spider/PigZombie/Cow/Chicken/Sheep） ----

use mc_world::entity::mob::kinds::{
    roll_death_loot, spawn_chicken, spawn_cow, spawn_pig_zombie, spawn_sheep, spawn_skeleton,
    spawn_spider, DropPattern, SHEEP_COLORS, SKELETON_BEHAVIOR, SPIDER_BEHAVIOR,
};

fn spawn_with(f: fn(&EntityIdCounter, &mut Random) -> Mob) -> Mob {
    let c = EntityIdCounter::new();
    let mut rng = Random::new(5);
    f(&c, &mut rng)
}

#[test]
fn skeleton_data() {
    // Skeleton.cpp:4-102
    let s = spawn_with(spawn_skeleton);
    assert_eq!(s.health, 10);
    assert_eq!(s.run_speed, 0.7, "未覆写 runSpeed → 默认 0.7");
    assert_eq!(SKELETON_BEHAVIOR.death_loot, 262); // arrow
    assert_eq!(SKELETON_BEHAVIOR.hurt_sound, "mob.skeletonhurt");
}

#[test]
fn skeleton_drop_pattern() {
    // dropDeathLoot：arrow × nextInt(3) + bone × nextInt(3)
    let mut rng = Random::new(11);
    let mut out = Vec::new();
    roll_death_loot(&DropPattern::SkeletonArrowsBones, 0, &mut rng, &mut out);
    assert!(out.iter().all(|(id, _)| *id == 262 || *id == 352));
}

#[test]
fn spider_data() {
    // Creeper.cpp（内容实为 Spider）:6-111
    let s = spawn_with(spawn_spider);
    assert_eq!(s.health, 8);
    assert_eq!(s.entity.bb_width, 1.4);
    assert_eq!(s.entity.bb_height, 0.9);
    assert_eq!(s.run_speed, 0.5);
    assert!(!s.entity.make_step_sound, "makeStepSound false");
    assert_eq!(SPIDER_BEHAVIOR.death_loot, 287); // string
}

#[test]
fn pig_zombie_data() {
    // PigZombie.cpp:7-138
    let pz = spawn_with(spawn_pig_zombie);
    assert_eq!(pz.health, 10);
    assert_eq!(pz.run_speed, 0.7);
    assert_eq!(pz.attack_damage, 5);
    assert!(pz.entity.fire_immune, "fireImmune");
}

#[test]
fn cow_data() {
    // Cow.cpp:6-79
    let cow = spawn_with(spawn_cow);
    assert_eq!(cow.health, 10);
    assert_eq!(cow.entity.bb_width, 0.9);
    assert_eq!(cow.entity.bb_height, 1.3);
}

#[test]
fn cow_leather_beef_pattern() {
    let mut rng = Random::new(21);
    let mut out = Vec::new();
    roll_death_loot(&DropPattern::CowLeatherBeef, 0, &mut rng, &mut out);
    let meat = out.iter().filter(|(id, _)| *id == 363).count();
    assert!(meat >= 1, "beef 至少 1（nextInt(3)+1）");
}

#[test]
fn chicken_data() {
    // Chicken.cpp:5-113
    let c = spawn_with(spawn_chicken);
    assert_eq!(c.health, 4);
    assert_eq!(c.entity.bb_width, 0.3);
    assert_eq!(c.entity.bb_height, 0.7);
}

#[test]
fn chicken_feather_meat_pattern() {
    let mut rng = Random::new(31);
    let mut out = Vec::new();
    roll_death_loot(&DropPattern::ChickenFeatherMeat, 0, &mut rng, &mut out);
    let meat = out.iter().filter(|(id, _)| *id == 365).count();
    assert_eq!(meat, 1, "chicken_raw 恒 1");
}

#[test]
fn sheep_data() {
    // Sheep.cpp:26-42
    let s = spawn_with(spawn_sheep);
    assert_eq!(s.health, 8);
    assert_eq!(s.entity.bb_width, 0.9);
    assert_eq!(s.entity.bb_height, 1.3);
    assert_eq!(SHEEP_COLORS.len(), 16);
    assert_eq!(SHEEP_COLORS[0], [1.0, 1.0, 1.0]);
    assert_eq!(SHEEP_COLORS[15], [0.1, 0.1, 0.1]);
}

#[test]
fn roll_death_loot_default_zero() {
    // 基类 deathLoot=0 → 无掉落
    let mut rng = Random::new(41);
    let mut out = Vec::new();
    roll_death_loot(&DropPattern::Default, 0, &mut rng, &mut out);
    assert!(out.is_empty());
}

#[test]
fn creeper_header_constants() {
    // Creeper.h 常量（实现缺失——源文件错位为 Spider 代码）
    let (swell_dir, max_swell) = mc_world::entity::mob::kinds::CREEPER_HEADER_CONSTANTS;
    assert_eq!(swell_dir, 16);
    assert_eq!(max_swell, 30);
}
