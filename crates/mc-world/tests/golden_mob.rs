//! Mob golden 测试（PORT-WORLD-033）：构造锚点 + hurt 链 + knockback + NBT + 变异。

use mc_core::random::Random;
use mc_world::entity::mob::{entity_event, Mob, MobLevel};
use mc_world::entity::{EntityIdCounter, EntityLevel, TOTAL_AIR_SUPPLY};

/// 记录型 MobLevel。
struct RecMobLevel {
    hurt_calls: Vec<i32>,
    spawns: Vec<(f32, f32, f32, i32, i32, i32)>,
    kill_scores: Vec<i32>,
    events: Vec<i32>,
    sounds: Vec<String>,
    client_side: bool,
}
impl RecMobLevel {
    fn new() -> Self {
        RecMobLevel {
            spawns: Vec::new(),
            kill_scores: Vec::new(),
            events: Vec::new(),
            sounds: Vec::new(),
            hurt_calls: Vec::new(),
            client_side: false,
        }
    }
}
impl EntityLevel for RecMobLevel {
    fn check_in_water(&self, _bb: &mc_world::phys::aabb::AABB) -> bool {
        false
    }
    fn check_in_lava(&self, _bb: &mc_world::phys::aabb::AABB) -> bool {
        false
    }
    fn hurt(&mut self, damage: i32) {
        self.hurt_calls.push(damage);
    }
}

impl MobLevel for RecMobLevel {
    fn spawn_at_location(&mut self, x: f32, y: f32, z: f32, item_id: i32, count: i32, aux: i32) {
        self.spawns.push((x, y, z, item_id, count, aux));
    }
    fn award_kill_score(&mut self, _victim_id: i32, score: i32) {
        self.kill_scores.push(score);
    }
    fn broadcast_entity_event(&mut self, _entity_id: i32, event: i32) {
        self.events.push(event);
    }
    fn play_sound(&mut self, name: &str) {
        self.sounds.push(name.to_string());
    }
    fn is_client_side(&self) -> bool {
        self.client_side
    }
}

fn mob_with_rng(seed: u64) -> (Mob, Random) {
    let c = EntityIdCounter::new();
    let mut rng = Random::new(seed as i64);
    let m = Mob::new(&c, &mut rng);
    (m, rng)
}

#[test]
fn mob_constructor_defaults() {
    let (m, _) = mob_with_rng(1);
    // 构造默认值（Mob.cpp:27-85 + _init :519-539）
    assert_eq!(m.health, 10);
    assert_eq!(m.invulnerable_duration, 20);
    assert_eq!(m.entity.foot_size, 0.5);
    assert!(m.entity.blocks_building);
    assert_eq!(m.walking_speed, 0.1);
    assert_eq!(m.run_speed, 0.7);
    assert_eq!(m.flying_speed, 0.02);
    assert_eq!(m.last_health, 20);
    assert_eq!(m.death_score, 0);
    assert!(!m.bypass_armor);
    assert_eq!(m.hurt_time, 0);
    assert_eq!(m.death_time, 0);
}

#[test]
fn mob_head_height_and_speeds() {
    let (m, _) = mob_with_rng(2);
    assert_eq!(m.head_height(), 1.8 * 0.85);
    assert_eq!(m.ambient_sound_interval(), 160);
    assert_eq!(m.walking_speed_modifier(), 0.7);
    assert!(m.is_mob());
    assert!(m.is_shootable());
    assert!(m.is_pickable());
    assert!(m.is_pushable());
}

#[test]
fn mob_hurt_normal_path() {
    let (mut m, mut rng) = mob_with_rng(3);
    let mut level = RecMobLevel::new();
    // 正常伤害：invulnerableTime=0 → 正常路径
    let hurt = m.hurt_base(5, None, &mut level, &mut rng);
    assert!(hurt);
    assert_eq!(m.health, 5); // 10 - 5
    assert_eq!(m.last_hurt, 5);
    assert_eq!(m.invulnerable_time, 20); // invulnerableDuration
    assert_eq!(m.hurt_time, 10);
    assert_eq!(m.hurt_duration, 10);
    // 事件：HURT 广播 + hurt 音效
    assert_eq!(level.events, vec![entity_event::HURT]);
    assert!(level.sounds.contains(&"random.hurt".to_string()));
}

#[test]
fn mob_hurt_invulnerable_weak_absorbed() {
    let (mut m, mut rng) = mob_with_rng(4);
    let mut level = RecMobLevel::new();
    // 第一击 5 → invulnerableTime=20、lastHurt=5
    m.hurt_base(5, None, &mut level, &mut rng);
    assert_eq!(m.health, 5);
    // 无敌帧内（>10）弱伤害 3 <= lastHurt 5 → 完全吸收
    let hurt = m.hurt_base(3, None, &mut level, &mut rng);
    assert!(!hurt, "弱伤害被吸收");
    assert_eq!(m.health, 5);
}

#[test]
fn mob_hurt_invulnerable_strong_partial() {
    let (mut m, mut rng) = mob_with_rng(5);
    let mut level = RecMobLevel::new();
    m.hurt_base(5, None, &mut level, &mut rng);
    // 无敌帧内强伤害 8 > lastHurt 5 → 差值 3 结算
    let hurt = m.hurt_base(8, None, &mut level, &mut rng);
    assert!(hurt);
    assert_eq!(m.health, 2); // 5 - (8-5)
    assert_eq!(m.last_hurt, 8);
    // 无敌帧内无音效/事件
    assert_eq!(level.events.len(), 1); // 仅第一次 HURT
}

#[test]
fn mob_hurt_lethal_triggers_die() {
    let (mut m, mut rng) = mob_with_rng(6);
    let mut level = RecMobLevel::new();
    // 致死伤害：health 10 → 0
    let hurt = m.hurt_base(10, None, &mut level, &mut rng);
    assert!(hurt);
    assert_eq!(m.health, 0);
    // die：DEATH 事件广播（基类 getDeathLoot=0 无掉落）
    assert!(level.events.contains(&entity_event::DEATH));
    assert!(level.spawns.is_empty(), "基类无掉落");
    // 死亡后再 hurt → false
    let hurt = m.hurt_base(1, None, &mut level, &mut rng);
    assert!(!hurt);
}

#[test]
fn mob_hurt_client_side_rejected() {
    let (mut m, _) = mob_with_rng(7);
    let mut level = RecMobLevel::new();
    level.client_side = true;
    let hurt = m.hurt_base(5, None, &mut level, &mut Random::new(0));
    assert!(!hurt);
    assert_eq!(m.health, 10);
}

#[test]
fn mob_knockback_values() {
    let (mut m, _) = mob_with_rng(8);
    // knockback：xd *= 0.5 等 + yd += 0.4 钳 0.4
    m.entity.xd = 2.0;
    m.entity.yd = 1.0;
    m.entity.zd = 0.0;
    // xd=zd=1（45°）：dd=invSqrt(2)≈0.707 → xa=-1*0.707*0.4=-0.283
    m.knockback(1.0, 1.0);
    assert!(
        (m.entity.xd - (2.0 * 0.5 - 1.0 * std::f32::consts::FRAC_1_SQRT_2 * 0.4)).abs() < 1e-4,
        "xd={}",
        m.entity.xd
    );
    assert!(
        (m.entity.yd - 0.4).abs() < 1e-6,
        "yd 钳 0.4: {}",
        m.entity.yd
    );
    // yd 已到 0.4，再 knockback 不超
    m.knockback(1.0, 1.0);
    assert!((m.entity.yd - 0.4).abs() < 1e-6, "yd 再钳");
}

#[test]
fn mob_heal_clamp() {
    let (mut m, _) = mob_with_rng(9);
    m.health = 5;
    m.heal(10);
    assert_eq!(m.health, 15);
    assert_eq!(m.invulnerable_time, 10); // duration/2
    m.heal(10);
    assert_eq!(m.health, 20, "钳 20");
    // 死亡后 heal 无效
    m.health = 0;
    m.heal(10);
    assert_eq!(m.health, 0);
}

#[test]
fn mob_fall_damage_ceil() {
    let (mut m, _rng) = mob_with_rng(10);
    let mut level = RecMobLevel::new();
    // ceil(3.5-3)=1 → hurt(1)
    m.cause_fall_damage(3.5, &mut level);
    assert_eq!(m.health, 9);
    // ceil(3.0-3)=0 → 无伤害
    m.cause_fall_damage(3.0, &mut level);
    assert_eq!(m.health, 9);
    // ceil(5.0-3)=2 -> hurt(2)：重置无敌帧（上一击 1 点在无敌帧内差值结算）
    m.invulnerable_time = 0;
    m.cause_fall_damage(5.0, &mut level);
    m.cause_fall_damage(5.0, &mut level);
    assert_eq!(m.health, 7);
}

#[test]
fn mob_nbt_roundtrip() {
    let (mut m, _) = mob_with_rng(11);
    m.health = 7;
    m.hurt_time = 3;
    m.death_time = 0;
    m.attack_time = 2;
    let mut map = std::collections::BTreeMap::new();
    m.add_additional_save_data(&mut map);
    let mut m2 = Mob::new(&EntityIdCounter::new(), &mut Random::new(0));
    m2.read_additional_save_data(&map);
    assert_eq!(m2.health, 7);
    assert_eq!(m2.hurt_time, 3);
    assert_eq!(m2.death_time, 0);
    assert_eq!(m2.attack_time, 2);
}

#[test]
fn mob_base_tick_counters() {
    let (mut m, _rng) = mob_with_rng(12);
    let mut level = RecMobLevel::new();
    // attackTime/hurtTime/invulnerableTime 递减（源 :184-186）
    m.attack_time = 3;
    m.hurt_time = 5;
    m.invulnerable_time = 10;
    m.base_tick(&mut level, false, false, false);
    assert_eq!(m.attack_time, 2);
    assert_eq!(m.hurt_time, 4);
    assert_eq!(m.invulnerable_time, 9);
    // airSupply 水下递减：非水下 → 重置 300
    m.entity.air_supply = 100;
    m.base_tick(&mut level, false, false, false);
    assert_eq!(m.entity.air_supply, TOTAL_AIR_SUPPLY);
    // 水下递减到 -20 → 重置 + hurt(2)
}

#[test]
fn mob_air_supply_drowning() {
    let (mut m, _rng) = mob_with_rng(13);
    let mut level = RecMobLevel::new();
    // 水下：airSupply 递减
    m.entity.air_supply = 0;
    m.base_tick(&mut level, false, true, false);
    assert_eq!(m.entity.air_supply, -1);
    // 到 -20 → 重置 0 + hurt(2)
    m.entity.air_supply = -19;
    let hurt_before = level.sounds.len();
    m.base_tick(&mut level, false, true, false);
    assert_eq!(m.entity.air_supply, 0);
    assert!(level.hurt_calls.contains(&2));
    let _ = hurt_before;
}

#[test]
fn mob_death_time_removal() {
    let (mut m, _rng) = mob_with_rng(14);
    let mut level = RecMobLevel::new();
    // health<=0 → deathTime++ → >20 移除
    m.health = 0;
    for _ in 0..20 {
        m.base_tick(&mut level, false, false, false);
    }
    assert_eq!(m.death_time, 20);
    assert!(!m.entity.removed, "deathTime=20 尚未超 20");
    m.base_tick(&mut level, false, false, false);
    assert_eq!(m.death_time, 21);
    assert!(m.entity.removed, "deathTime>20 移除");
}

/// 源 `EntityEvent` 常量（EntityEvent.h:8-20；PORT-NET-070 勘误 HURT=2）。
#[test]
fn entity_event_constants_match_source() {
    assert_eq!(entity_event::JUMP, 1);
    assert_eq!(entity_event::HURT, 2);
    assert_eq!(entity_event::DEATH, 3);
    assert_eq!(entity_event::USE_ITEM_COMPLETE, 9);
    assert_eq!(entity_event::EAT_GRASS, 10);
}

/// 源 `Mob::getHurtSound()/getDeathSound()` 基类默认与 Zombie 覆写（Mob.cpp:461-469）。
#[test]
fn mob_sound_names_follow_kind_behavior() {
    let (base, _) = mob_with_rng(15);
    assert_eq!(base.hurt_sound(), "random.hurt");
    assert_eq!(base.death_sound(), "random.hurt");
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(3);
    let zombie = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
    assert_eq!(zombie.hurt_sound(), "mob.zombiehurt");
    assert_eq!(zombie.death_sound(), "mob.zombiedeath");
}

/// 源 `Mob::handleEntityEvent(HURT)`（Mob.cpp:988-997）：字段重置 + 受伤音 + hurt(NULL,0) 早退。
#[test]
fn mob_handle_entity_event_hurt_resets_fields_and_keeps_health() {
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(3);
    let mut m = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
    m.walk_anim_speed = 0.0;
    m.hurt_dir = 4.0;
    m.invulnerable_time = 0;
    m.hurt_time = 0;
    m.hurt_duration = 0;
    let mut level = RecMobLevel::new();
    level.client_side = true;
    let mut ev_rng = Random::new(9);
    m.handle_entity_event(entity_event::HURT, &mut level, &mut ev_rng);
    assert_eq!(m.walk_anim_speed, 1.5);
    assert_eq!(m.invulnerable_time, m.invulnerable_duration);
    assert_eq!(m.hurt_time, 10);
    assert_eq!(m.hurt_duration, 10);
    assert_eq!(m.hurt_dir, 0.0);
    assert_eq!(level.sounds, vec!["mob.zombiehurt".to_string()]);
    // 客户端 Mob::hurt 首行直接返回 → health 不变、无广播
    assert_eq!(m.health, 12);
    assert!(level.events.is_empty());
}

/// 源 `Mob::handleEntityEvent(HURT)` 服务端：hurt(NULL,0) 因 invulnerableTime 已置满且
/// dmg(0) <= lastHurt(0) 早退 → 无广播、无 health 变化（Mob.cpp:400-401）。
#[test]
fn mob_handle_entity_event_hurt_server_hurt_early_returns() {
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(3);
    let mut m = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
    let mut level = RecMobLevel::new(); // client_side=false
    let mut ev_rng = Random::new(9);
    m.handle_entity_event(entity_event::HURT, &mut level, &mut ev_rng);
    assert_eq!(m.health, 12);
    assert_eq!(m.last_hurt, 0);
    assert_eq!(m.invulnerable_time, m.invulnerable_duration);
    assert_eq!(level.sounds, vec!["mob.zombiehurt".to_string()]);
    assert!(level.events.is_empty());
}

/// 源 `Mob::handleEntityEvent(DEATH)`（Mob.cpp:998-1001）：死亡音 + health=0 + die(NULL)，
/// 客户端 die 无广播/掉落。
#[test]
fn mob_handle_entity_event_death_sets_health_and_client_no_drop() {
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(3);
    let mut m = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
    let mut level = RecMobLevel::new();
    level.client_side = true;
    let mut ev_rng = Random::new(9);
    m.handle_entity_event(entity_event::DEATH, &mut level, &mut ev_rng);
    assert_eq!(m.health, 0);
    assert_eq!(level.sounds, vec!["mob.zombiedeath".to_string()]);
    assert!(level.events.is_empty(), "客户端 die 不广播 DEATH");
    assert!(level.spawns.is_empty(), "客户端 die 无掉落");
}

/// 源 `Mob::handleEntityEvent` 其它事件 → Entity 基类空（Entity.h:101）。
#[test]
fn mob_handle_entity_event_other_id_is_noop() {
    let (mut m, _) = mob_with_rng(16);
    m.walk_anim_speed = 0.25;
    let mut level = RecMobLevel::new();
    level.client_side = true;
    let mut ev_rng = Random::new(9);
    m.handle_entity_event(entity_event::JUMP, &mut level, &mut ev_rng);
    assert_eq!(m.walk_anim_speed, 0.25);
    assert_eq!(m.health, 10);
    assert!(level.sounds.is_empty());
    assert!(level.events.is_empty());
}

/// PORT-NET-094：`Mob::causeFallDamage` → `hurt(NULL,dmg)` 使用 `Mob::random` 成员（hurtDir 随机）。
#[test]
fn mob_fall_damage_uses_mob_random_for_hurt_dir() {
    let (mut m, _rng) = mob_with_rng(12);
    m.random = Random::new(77);
    m.invulnerable_time = 0;
    let mut level = RecMobLevel::new();
    m.cause_fall_damage(5.0, &mut level);
    let mut r = Random::new(77);
    let want = (r.next_float() * 2.0) as i32 as f32 * 180.0;
    assert_eq!(m.hurt_dir, want);
    assert_eq!(m.health, 10 - 2);
    assert_eq!(level.events, vec![entity_event::HURT]);
}

/// PORT-NET-094：`Mob::outOfWorld` 覆写 → `hurt(NULL,4)` 使用 `Mob::random` 成员。
#[test]
fn mob_out_of_world_uses_mob_random_for_hurt_dir() {
    let (mut m, _rng) = mob_with_rng(13);
    m.random = Random::new(88);
    m.invulnerable_time = 0;
    let mut level = RecMobLevel::new();
    m.out_of_world_mob(&mut level);
    let mut r = Random::new(88);
    let want = (r.next_float() * 2.0) as i32 as f32 * 180.0;
    assert_eq!(m.hurt_dir, want);
    assert_eq!(m.health, 10 - 4);
}
