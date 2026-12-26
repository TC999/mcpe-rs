//! Monster/Animal kinds golden 测试（PORT-WORLD-039）：构造覆写 + 行为 + 变异。

use mc_core::nbt::Tag;
use mc_core::random::Random;
use mc_world::entity::mob::kinds::{
    mob_types, spawn_pig, spawn_zombie, ANIMAL_AMBIENT_INTERVAL, ANIMAL_FLEE_TICKS, FEATHER_ID,
    MONSTER_BASE_ATTACK_DAMAGE, PIG_BEHAVIOR, PORKCHOP_RAW_ID, ZOMBIE_BEHAVIOR,
};
use mc_world::entity::mob::player::Player;
use mc_world::entity::mob::{Mob, MobLevel};
use mc_world::entity::EntityIdCounter;
use mc_world::item_instance::ItemInstance;
use mc_world::level::Level;
use std::collections::BTreeMap;

#[derive(Default)]
struct RecLevel {
    spawns: Vec<(f32, f32, f32, i32, i32, i32)>,
}
impl MobLevel for RecLevel {
    fn spawn_at_location(&mut self, x: f32, y: f32, z: f32, i: i32, c: i32, a: i32) {
        self.spawns.push((x, y, z, i, c, a));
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

/// PORT-NET-090：`Mob::die` → `dropDeathLoot` 接线（`KindExtras.drop` 模式 + `Mob::random` 逐字对拍）。
#[test]
fn die_drops_kind_loot_matching_patterns_and_uses_mob_random() {
    type SpawnFn = fn(&EntityIdCounter, &mut Random) -> Mob;
    let cases: [(SpawnFn, DropPattern, i32); 5] = [
        (
            spawn_skeleton,
            DropPattern::SkeletonArrowsBones,
            SKELETON_BEHAVIOR.death_loot,
        ),
        (spawn_cow, DropPattern::CowLeatherBeef, 0),
        (spawn_chicken, DropPattern::ChickenFeatherMeat, 0),
        (spawn_pig_zombie, DropPattern::PigZombieGold, 0),
        (spawn_pig, DropPattern::Default, PIG_BEHAVIOR.death_loot),
    ];
    for (spawn, pattern, death_loot) in cases {
        let mut saw_drop = false;
        for seed in 0..24i64 {
            let c = EntityIdCounter::new();
            let mut spawn_rng = Random::new(1);
            let mut mob = spawn(&c, &mut spawn_rng);
            mob.random = Random::new(seed);
            mob.entity.set_pos(2.5, 64.0, 3.5);
            let mut level = RecLevel::default();
            mob.die(false, &mut level);
            let mut expect_rng = Random::new(seed);
            let mut expected = Vec::new();
            roll_death_loot(&pattern, death_loot, &mut expect_rng, &mut expected);
            let want: Vec<(f32, f32, f32, i32, i32, i32)> = expected
                .iter()
                .map(|(item, count)| (2.5, 64.0, 3.5, *item, *count, 0))
                .collect();
            assert_eq!(level.spawns, want, "pattern={pattern:?} seed={seed}");
            if !want.is_empty() {
                saw_drop = true;
            }
        }
        assert!(saw_drop, "pattern={pattern:?} 24 个 seed 内应有掉落");
    }
}

/// 源 Zombie::die（Zombie.cpp:109-116）：`super::die` 后非客户端 `random.nextInt(4)==0` 掉羽毛。
#[test]
fn zombie_die_feather_uses_mob_random_and_entity_position() {
    let mut saw_drop = false;
    for seed in 0..24i64 {
        let mut z = spawn_with(spawn_zombie);
        z.random = Random::new(seed);
        z.entity.set_pos(1.5, 64.0, 2.5);
        let mut level = RecLevel::default();
        z.die(false, &mut level);
        let mut expect_rng = Random::new(seed);
        let want: Vec<(f32, f32, f32, i32, i32, i32)> = if expect_rng.next_int_bounded(4) == 0 {
            let count = expect_rng.next_int_bounded(1) + 1;
            vec![(1.5, 64.0, 2.5, FEATHER_ID, count, 0)]
        } else {
            Vec::new()
        };
        assert_eq!(level.spawns, want, "seed={seed}");
        if !want.is_empty() {
            saw_drop = true;
        }
    }
    assert!(saw_drop, "24 个 seed 内应出现羽毛掉落");
}

/// 客户端侧 `die` 不触发掉落（源 `!level->isClientSide` 守卫）。
#[test]
fn client_side_die_does_not_drop_loot() {
    let c = EntityIdCounter::new();
    let mut spawn_rng = Random::new(1);
    let mut pig = spawn_pig(&c, &mut spawn_rng);
    pig.random = Random::new(123);
    // 使用 is_client_side=true 的记录实现：改造一个自定义 impl
    struct ClientRec {
        spawns: Vec<(f32, f32, f32, i32, i32, i32)>,
    }
    impl MobLevel for ClientRec {
        fn spawn_at_location(&mut self, x: f32, y: f32, z: f32, i: i32, c: i32, a: i32) {
            self.spawns.push((x, y, z, i, c, a));
        }
        fn award_kill_score(&mut self, _v: i32, _s: i32) {}
        fn broadcast_entity_event(&mut self, _id: i32, _e: i32) {}
        fn play_sound(&mut self, _n: &str) {}
        fn is_client_side(&self) -> bool {
            true
        }
    }
    let mut client = ClientRec { spawns: Vec::new() };
    pig.die(false, &mut client);
    assert!(client.spawns.is_empty(), "客户端 die 无掉落");
}

/// PORT-NET-094：`Sheep::dropDeathLoot`（Sheep.cpp:171-180）未剪毛掉 `cloth×1`（aux=颜色）。
#[test]
fn sheep_drop_death_loot_cloth_unless_sheared() {
    use mc_world::entity::mob::kinds::{SHEEP_BEHAVIOR, SHEEP_CLOTH_ID};
    let mut s = spawn_with(spawn_sheep);
    s.entity.set_pos(2.0, 64.0, 3.0);
    assert!(!s.sheep_is_sheared());
    assert_eq!(s.sheep_color(), 0);
    let mut level = RecLevel::default();
    s.die(false, &mut level);
    assert_eq!(level.spawns, vec![(2.0, 64.0, 3.0, SHEEP_CLOTH_ID, 1, 0)]);
    // 颜色 → aux
    let mut s2 = spawn_with(spawn_sheep);
    s2.sheep_set_color(5);
    assert_eq!(s2.sheep_color(), 5);
    let mut level2 = RecLevel::default();
    s2.die(false, &mut level2);
    assert_eq!(level2.spawns, vec![(0.0, 0.0, 0.0, 35, 1, 5)]);
    // 剪毛后不掉落；颜色位保留
    let mut s3 = spawn_with(spawn_sheep);
    s3.sheep_set_color(9);
    s3.sheep_set_sheared(true);
    assert!(s3.sheep_is_sheared());
    assert_eq!(s3.sheep_color(), 9, "剪毛位不影响颜色");
    let mut level3 = RecLevel::default();
    s3.die(false, &mut level3);
    assert!(level3.spawns.is_empty());
    // setSheared(false) 清除 0x10
    s3.sheep_set_sheared(false);
    assert!(!s3.sheep_is_sheared());
    assert_eq!(s3.sheep_color(), 9);
    // getDeathLoot 快照 = cloth
    assert_eq!(SHEEP_BEHAVIOR.death_loot, SHEEP_CLOTH_ID);
    assert_eq!(SHEEP_BEHAVIOR.death_loot, 35);
}

/// PORT-NET-096：`Sheep::interact`（Sheep.cpp:87-103）手持剪刀剪毛 → cloth×count（速度扰动）+ hurt(1)。
#[test]
fn sheep_interact_shears_and_drops_cloth() {
    let mut level = Level::new();
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(1);
    let player = Player::new(&counter, &mut rng, false, (0, 64, 0));
    level.add_player(player);
    level.entities[0]
        .inventory
        .base
        .set_item(40, Some(&ItemInstance::new(359, 1, 0)));
    assert!(level.entities[0].inventory.move_to_selected_slot(40, false));
    let mut sheep = spawn_with(spawn_sheep);
    sheep.entity.set_pos(2.5, 64.0, 2.5);
    sheep.random = Random::new(7);
    assert!(!sheep.sheep_is_sheared());
    let ret = mc_world::entity::mob::kinds::sheep_interact(&mut level, &mut sheep, 0);
    assert!(!ret, "源返回 super::interact = false");
    assert!(sheep.sheep_is_sheared());
    assert!(
        (1..=3).contains(&level.item_entities.len()),
        "count = 1 + nextInt(3): {}",
        level.item_entities.len()
    );
    for it in &level.item_entities {
        assert_eq!(it.item.id, 35);
        assert_eq!(it.item.count, 1);
        assert_eq!(it.item.aux_value, 0);
        assert_eq!(it.throw_time, 10);
        assert_eq!((it.entity.x, it.entity.y, it.entity.z), (2.5, 65.0, 2.5));
    }
    assert_eq!(
        level.entities[0]
            .inventory
            .get_selected()
            .unwrap()
            .aux_value,
        1,
        "shears hurt(1)"
    );
    // 已剪毛 → 不生成、不再消耗剪刀
    let before = level.item_entities.len();
    let aux = level.entities[0]
        .inventory
        .get_selected()
        .unwrap()
        .aux_value;
    assert!(!mc_world::entity::mob::kinds::sheep_interact(
        &mut level, &mut sheep, 0
    ));
    assert_eq!(level.item_entities.len(), before);
    assert_eq!(
        level.entities[0]
            .inventory
            .get_selected()
            .unwrap()
            .aux_value,
        aux
    );
}

/// PORT-NET-096：非剪刀 → 无剪毛副作用。
#[test]
fn sheep_interact_requires_shears() {
    let mut level = Level::new();
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(1);
    let player = Player::new(&counter, &mut rng, false, (0, 64, 0));
    level.add_player(player);
    level.entities[0]
        .inventory
        .base
        .set_item(40, Some(&ItemInstance::new(3, 1, 0)));
    assert!(level.entities[0].inventory.move_to_selected_slot(40, false));
    let mut sheep = spawn_with(spawn_sheep);
    assert!(!mc_world::entity::mob::kinds::sheep_interact(
        &mut level, &mut sheep, 0
    ));
    assert!(!sheep.sheep_is_sheared());
    assert!(level.item_entities.is_empty());
}

/// PORT-NET-096：`Sheep` NBT `Sheared`/`Color`（Sheep.cpp:108-120）。
#[test]
fn sheep_nbt_roundtrip_sheared_and_color() {
    let mut s = spawn_with(spawn_sheep);
    s.sheep_set_color(5);
    s.sheep_set_sheared(true);
    let mut tag = BTreeMap::new();
    s.add_additional_save_data(&mut tag);
    assert_eq!(tag.get("Sheared"), Some(&Tag::Byte(1)));
    assert_eq!(tag.get("Color"), Some(&Tag::Byte(5)));
    let mut loaded = spawn_with(spawn_sheep);
    loaded.read_additional_save_data(&tag);
    assert!(loaded.sheep_is_sheared());
    assert_eq!(loaded.sheep_color(), 5);
    // 非羊不写这两个字段
    let pig = spawn_with(spawn_pig);
    let mut pig_tag = BTreeMap::new();
    pig.add_additional_save_data(&mut pig_tag);
    assert!(!pig_tag.contains_key("Sheared"));
    assert!(!pig_tag.contains_key("Color"));
}

/// PORT-NET-098：`DyePowderItem::interactEnemy`（染羊，DyePowderItem.cpp:111-124）。
#[test]
fn dye_interact_enemy_dyes_only_unsheared_sheep() {
    use mc_world::entity::mob::kinds::{cloth_tile_data_for_item_aux_value, dye_interact_enemy};
    assert_eq!(cloth_tile_data_for_item_aux_value(1), 14);
    assert_eq!(cloth_tile_data_for_item_aux_value(0), 15);
    let mut sheep = spawn_with(spawn_sheep);
    let mut item = ItemInstance::new(351, 2, 1);
    dye_interact_enemy(&mut item, &mut sheep);
    assert_eq!(sheep.sheep_color(), 14, "红色染料 aux=1 → cloth data 14");
    assert_eq!(item.count, 1);
    // 颜色相同 → 不消耗
    dye_interact_enemy(&mut item, &mut sheep);
    assert_eq!(sheep.sheep_color(), 14);
    assert_eq!(item.count, 1);
    // 已剪毛 → 不染色不消耗
    sheep.sheep_set_sheared(true);
    let mut item2 = ItemInstance::new(351, 3, 4);
    dye_interact_enemy(&mut item2, &mut sheep);
    assert_eq!(sheep.sheep_color(), 14);
    assert_eq!(item2.count, 3);
    // 非羊 → 无变化
    let mut pig = spawn_with(spawn_pig);
    let mut item3 = ItemInstance::new(351, 1, 4);
    dye_interact_enemy(&mut item3, &mut pig);
    assert_eq!(item3.count, 1);
    // 非染料物品 → 无变化
    let mut sheep2 = spawn_with(spawn_sheep);
    let mut shears = ItemInstance::new(359, 1, 0);
    dye_interact_enemy(&mut shears, &mut sheep2);
    assert_eq!(sheep2.sheep_color(), 0);
    assert_eq!(shears.count, 1);
}

/// PORT-NET-098：`Sheep::getSheepColor`（Sheep.cpp:148-165）逐 seed 对拍。
#[test]
fn sheep_get_color_matches_source_distribution() {
    use mc_world::entity::mob::kinds::sheep_get_color;
    let mut saw_nonzero = false;
    for seed in 0..96i64 {
        let mut r = Random::new(seed);
        let got = sheep_get_color(&mut r);
        let mut r2 = Random::new(seed);
        let n = r2.next_int_bounded(100);
        let expect = if n < 5 {
            15
        } else if n < 10 {
            7
        } else if n < 15 {
            8
        } else if n < 18 {
            12
        } else if r2.next_int_bounded(500) == 0 {
            6
        } else {
            0
        };
        assert_eq!(got, expect, "seed={seed}");
        if got != 0 {
            saw_nonzero = true;
        }
    }
    assert!(saw_nonzero, "应有非白色结果");
}
