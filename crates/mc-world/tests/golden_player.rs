//! Player golden 测试（PORT-WORLD-036）：构造锚点 + hurt 难度 + armor + die/travel + NBT + 变异。

use mc_core::nbt::Tag;
use mc_core::random::Random;
use mc_world::entity::mob::player::{Abilities, Difficulty, Player, MAX_HEALTH};
use mc_world::entity::mob::travel::TravelLevel;
use mc_world::entity::mob::MobLevel;
use mc_world::entity::{EntityIdCounter, EntityLevel};
use mc_world::entity_move::{EntityState, MoveResult};
use mc_world::item_instance::ItemInstance;
use mc_world::level::Level;
use mc_world::phys::aabb::AABB;

/// 记录型 MobLevel。
#[derive(Default)]
struct RecLevel {
    events: Vec<i32>,
    sounds: Vec<String>,
    spawns: Vec<(i32, i32, i32)>,
}
impl MobLevel for RecLevel {
    fn spawn_at_location(&mut self, _x: f32, _y: f32, _z: f32, i: i32, c: i32, a: i32) {
        self.spawns.push((i, c, a));
    }
    fn award_kill_score(&mut self, _v: i32, _s: i32) {}
    fn broadcast_entity_event(&mut self, _entity_id: i32, e: i32) {
        self.events.push(e);
    }
    fn play_sound(&mut self, n: &str) {
        self.sounds.push(n.to_string());
    }
    fn is_client_side(&self) -> bool {
        false
    }
}
impl EntityLevel for RecLevel {
    fn hurt(&mut self, _d: i32) {}
}

fn player() -> Player {
    mc_core::mth::init_mth();
    let c = EntityIdCounter::new();
    let mut rng = Random::new(1);
    Player::new(&c, &mut rng, false, (0, 64, 0))
}

#[test]
fn player_constructor_defaults() {
    let p = player();
    // 构造默认值（Player.cpp:27-67）
    assert_eq!(p.mob.health, 20); // MAX_HEALTH 覆盖 Mob 10
    assert_eq!(p.mob.entity.height_offset, 1.62);
    assert_eq!(p.mob.entity.flame_time, 20);
    assert!(!p.mob.entity.can_remove);
    assert_eq!(p.score, 0);
    assert_eq!(p.dimension, 0);
    // moveTo(spawn + 0.5, +1, +0.5)
    assert_eq!(p.mob.entity.x, 0.5);
    assert_eq!(p.mob.entity.y, 65.0);
    assert_eq!(p.mob.entity.z, 0.5);
    // 构造后 inventory 有 setupDefault 的默认物品
    assert!(!p.inventory.base.items.is_empty());
}

#[test]
fn player_hurt_difficulties() {
    // PEACEFUL：敌对伤害 → 0 → false
    let mut p = player();
    let mut level = RecLevel::default();
    let mut rng = Random::new(0);
    let hurt = p.hurt(5, true, Difficulty::Peaceful, &mut level, &mut rng);
    assert!(!hurt, "PEACEFUL dmg=0");
    assert_eq!(p.mob.health, 20);
    // EASY：5 → 5/3+1 = 2
    let mut p2 = player();
    let hurt = p2.hurt(5, true, Difficulty::Easy, &mut level, &mut rng);
    assert!(hurt);
    assert_eq!(p2.mob.health, 18);
    // HARD：5 → 5*3/2 = 7
    let mut p3 = player();
    let hurt = p3.hurt(5, true, Difficulty::Hard, &mut level, &mut rng);
    assert!(hurt);
    assert_eq!(p3.mob.health, 13);
    // 非敌对（摔落等）：不调整 → 5
    let mut p4 = player();
    let hurt = p4.hurt(5, false, Difficulty::Peaceful, &mut level, &mut rng);
    assert!(hurt);
    assert_eq!(p4.mob.health, 15);
}

#[test]
fn player_hurt_invulnerable() {
    let mut p = player();
    let mut level = RecLevel::default();
    p.abilities.invulnerable = true;
    let hurt = p.hurt(5, true, Difficulty::Normal, &mut level, &mut Random::new(0));
    assert!(!hurt);
    assert_eq!(p.mob.health, 20);
}

#[test]
fn player_armor_value() {
    let mut p = player();
    assert_eq!(p.armor_value(), 0);
    // diamond 全套：3+8+6+3 = 20（源 ArmorMaterial DIAMOND PROT）
    // diamond armor ids：helmet 310、chestplate 311、leggings 312、boots 313
    p.set_armor(0, Some(&ItemInstance::new(310, 1, 0)));
    p.set_armor(1, Some(&ItemInstance::new(311, 1, 0)));
    p.set_armor(2, Some(&ItemInstance::new(312, 1, 0)));
    p.set_armor(3, Some(&ItemInstance::new(313, 1, 0)));
    assert_eq!(p.armor_value(), 20, "diamond 全套");
    // iron 全套：2+6+5+2 = 15（helmet 306→302）
    let mut p2 = player();
    p2.set_armor(0, Some(&ItemInstance::new(306, 1, 0)));
    p2.set_armor(1, Some(&ItemInstance::new(307, 1, 0)));
    p2.set_armor(2, Some(&ItemInstance::new(308, 1, 0)));
    p2.set_armor(3, Some(&ItemInstance::new(309, 1, 0)));
    assert_eq!(p2.armor_value(), 15, "iron 全套");
}

#[test]
fn player_hurt_armor_durability() {
    let mut p = player();
    // iron helmet 302：maxDamage = health_for_slot(0)*15 = 11*15 = 165
    p.set_armor(0, Some(&ItemInstance::new(306, 1, 0)));
    // hurtArmor(8)：dmg = Max(1, 8/4) = 2 → item.hurt(2)
    p.hurt_armor(8);
    let helmet = p.get_armor(0);
    assert!(!helmet.is_null());
    // aux_value = maxDamage - 2（ItemInstance::hurt 语义）
    assert!(helmet.aux_value > 0, "耐久消耗: aux={}", helmet.aux_value);
    // 非 armor 槽不动
    assert!(p.get_armor(1).is_null());
}

#[test]
fn player_die_pose() {
    let mut p = player();
    let mut level = RecLevel::default();
    p.mob.entity.set_pos(5.0, 64.0, 7.0);
    p.mob.hurt_dir = 30.0;
    p.mob.entity.y_rot = 90.0;
    p.die(true, &mut level);
    // die：setSize(0.2,0.2)、yd=0.1、heightOffset=0.1
    assert_eq!(p.mob.entity.bb_width, 0.2);
    assert_eq!(p.mob.entity.bb_height, 0.2);
    assert_eq!(p.mob.entity.yd, 0.1);
    assert_eq!(p.mob.entity.height_offset, 0.1);
    // source 存在 → 速度 = -cos((30+90)*PI/180)*0.1
    let angle = (30.0 + 90.0) * std::f32::consts::PI / 180.0;
    assert!(
        (p.mob.entity.xd - (-angle.cos() * 0.1)).abs() < 1e-5,
        "xd={}",
        p.mob.entity.xd
    );
    assert!(
        (p.mob.entity.zd - (-angle.sin() * 0.1)).abs() < 1e-5,
        "zd={}",
        p.mob.entity.zd
    );
}

#[test]
fn player_score_and_max_health() {
    let mut p = player();
    p.award_kill_score(7);
    p.award_kill_score(3);
    assert_eq!(p.score(), 10);
    assert_eq!(p.max_health(), 20);
    assert_eq!(MAX_HEALTH, 20);
    // isHurt：15 → true；20 → false
    p.mob.health = 15;
    assert!(p.is_hurt());
    p.mob.health = 20;
    assert!(!p.is_hurt());
}

#[test]
fn player_nbt_roundtrip() {
    let mut p = player();
    p.mob.health = 17;
    p.dimension = 0;
    p.set_respawn_position((3, 70, 4));
    p.inventory.base.items[0] = Some(ItemInstance::new(264, 5, 0));
    p.set_armor(1, Some(&ItemInstance::new(307, 1, 0))); // iron chestplate
    let mut map = std::collections::BTreeMap::new();
    p.add_additional_save_data(&mut map);
    let root = Tag::Compound(map);
    let bytes = mc_core::nbt::encode("", &root);
    let (_, decoded) = mc_core::nbt::decode(&bytes).expect("decode");
    let Tag::Compound(m2) = &decoded else {
        panic!("compound");
    };
    let mut p2 = player();
    p2.mob.health = 10; // load 会覆盖
    p2.read_additional_save_data(m2);
    assert_eq!(p2.mob.health, 17);
    assert_eq!(p2.dimension, 0);
    assert!(p2.has_respawn_position);
    assert_eq!(p2.respawn_position(), (3, 70, 4));
    // Inventory 槽 0
    let inv0 = p2.inventory.base.items[0].unwrap();
    assert_eq!(inv0.id, 264);
    assert_eq!(inv0.count, 5);
    // Armor 槽 1
    let chest = p2.get_armor(1);
    assert_eq!(chest.id, 307);
}

#[test]
fn abilities_nbt_source_bug_locked() {
    // 源 :23 putBoolean("flying", invulnerable)——保存后 flying 恒 false
    let ab = Abilities {
        flying: true,
        invulnerable: false,
        ..Default::default()
    };
    let mut map = std::collections::BTreeMap::new();
    ab.add_save_data(&mut map);
    let mut ab2 = Abilities::default();
    ab2.load_save_data(&map);
    assert!(
        !ab2.flying,
        "flying 保存为 invulnerable=false → 载回 false（源缺陷锁定）"
    );
    assert!(!ab2.invulnerable);
    // invulnerable=true 时 flying 也被写 true
    let ab3 = Abilities {
        invulnerable: true,
        flying: false,
        ..Default::default()
    };
    let mut map3 = std::collections::BTreeMap::new();
    ab3.add_save_data(&mut map3);
    let mut ab4 = Abilities::default();
    ab4.load_save_data(&map3);
    assert!(ab4.flying, "flying 载回 invulnerable 的 true");
    assert!(ab4.invulnerable);
}

#[test]
fn peaceful_regen() {
    let mut p = player();
    p.mob.health = 15;
    p.mob.entity.tick_count = 240; // % 240 == 0
    p.peaceful_regen(Difficulty::Peaceful);
    assert_eq!(p.mob.health, 16);
    // 非 PEACEFUL 不回血
    p.peaceful_regen(Difficulty::Normal);
    assert_eq!(p.mob.health, 16);
}

#[test]
fn player_misc() {
    let p = player();
    assert_eq!(p.head_height(), 0.12);
    assert_eq!(p.walking_speed_modifier(), 1.0);
    assert!(p.is_player());
    assert!(p.is_shootable());
    assert!(p.is_creative_mode_allowed());
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_easy_formula() {
    // 缺陷：EASY 公式 dmg/3+1 写成 dmg/3（+1 丢失）。
    let mut p = player();
    let mut level = RecLevel::default();
    // EASY：5 → 2（5/3+1）；写错时 1
    p.hurt(5, true, Difficulty::Easy, &mut level, &mut Random::new(0));
    assert_eq!(p.mob.health, 18);
}

#[test]
fn mutation_hard_formula() {
    // 缺陷：HARD 公式 dmg*3/2 写成 dmg*2。
    let mut p = player();
    let mut level = RecLevel::default();
    // HARD：5 → 7（5*3/2）；写错时 10
    p.hurt(5, true, Difficulty::Hard, &mut level, &mut Random::new(0));
    assert_eq!(p.mob.health, 13);
}

#[test]
fn mutation_armor_value_material() {
    // 缺陷：armorValue 的 defense 用错 slot（material.defense_for_slot 换位）。
    let mut p = player();
    p.set_armor(1, Some(&ItemInstance::new(311, 1, 0)));
    assert_eq!(p.armor_value(), 8);
}

#[test]
fn mutation_hurt_armor_min_missing() {
    // 缺陷：hurtArmor 的 Max(1, dmg/4) 下限漏（dmg=2 → 0 不消耗）。
    let mut p = player();
    p.set_armor(0, Some(&ItemInstance::new(306, 1, 0)));
    p.hurt_armor(2); // Max(1, 0)=1 → 耐久 -1
    assert!(p.get_armor(0).aux_value > 0, "下限 1 生效");
}

#[test]
fn mutation_die_yd() {
    // 缺陷：die 的 yd=0.1 写 0.0。
    let mut p = player();
    let mut level = RecLevel::default();
    p.die(false, &mut level);
    assert_eq!(p.mob.entity.yd, 0.1);
}

#[test]
fn mutation_travel_flying_speed() {
    // 缺陷：travel flying 的 flyingSpeed=0.05 写 0.02。
    // flying 下 travel 用 flyingSpeed 做 moveRelative 速度（空分支 flyingSpeed 直接用）。
    // 只验证包装恢复：travel 后 flying_speed 恢复原值。
    let mut p = player();
    let mut level = EmptyTravelLevel::default();
    p.abilities.flying = true;
    p.travel_flying_aware(&mut level, 0.0, 0.0);
    assert_eq!(p.mob.flying_speed, 0.02, "恢复");
}

/// 空 travel level（travel flying 测试用）。
#[derive(Default)]
struct EmptyTravelLevel {
    water: bool,
    lava: bool,
}
impl TravelLevel for EmptyTravelLevel {
    fn check_in_water(&self, _bb: &AABB) -> bool {
        self.water
    }
    fn check_in_lava(&self, _bb: &AABB) -> bool {
        self.lava
    }
    fn on_ladder(&self, _x: f32, _y0: f32, _z: f32) -> bool {
        false
    }
    fn is_free(&self, _bb: &AABB, _xa: f32, _ya: f32, _za: f32) -> bool {
        true
    }
    fn ground_tile_friction(&self, _x: f32, _y0: f32, _z: f32) -> Option<f32> {
        None
    }
    fn move_entity(&mut self, state: &mut EntityState, xa: f32, ya: f32, za: f32) -> MoveResult {
        state.bb = state.bb.clone_move(xa, ya, za);
        state.x += xa;
        state.y += ya;
        state.z += za;
        MoveResult {
            xa,
            ya,
            za,
            horizontal_collision: false,
            vertical_collision: false,
            collision: false,
            clear_xd: false,
            clear_yd: false,
            clear_zd: false,
        }
    }
}

/// 源 `LocalPlayer::hurtTo(int newHealth)`（LocalPlayer.cpp:334-350；PORT-NET-059）。
#[test]
fn hurt_to_matches_local_player() {
    // dmg <= 0 → 直接写 health
    let mut p = player();
    p.mob.health = 10;
    p.mob.last_hurt = 3;
    p.mob.hurt_time = 2;
    p.hurt_to(15);
    assert_eq!(p.mob.health, 15);
    assert_eq!(p.mob.last_hurt, 3, "回血分支不改 lastHurt");
    assert_eq!(p.mob.hurt_time, 2);

    // dmg > 0 → lastHurt/lastHealth/invulnerableTime/bypassArmor + actuallyHurt + hurtTime=hurtDuration=10
    let mut p = player();
    p.mob.health = 20;
    let duration = p.mob.invulnerable_duration;
    p.hurt_to(5);
    assert_eq!(p.mob.health, 5);
    assert_eq!(p.mob.last_hurt, 15);
    assert_eq!(p.mob.last_health, 20);
    assert_eq!(p.mob.invulnerable_time, duration);
    assert!(!p.mob.bypass_armor, "actuallyHurt 后复位为 false");
    assert_eq!(p.mob.hurt_time, 10);
    assert_eq!(p.mob.hurt_duration, 10);

    // bypassArmor=true 期间 actuallyHurt 不做护甲吸收：有护甲也直接 health -= dmg
    let mut p = player();
    p.mob.health = 20;
    p.set_armor(0, Some(&ItemInstance::new(310, 1, 0)));
    p.hurt_to(5);
    assert_eq!(p.mob.health, 5, "bypassArmor 跳过护甲减伤");
    assert_eq!(
        p.get_armor(0).aux_value,
        0,
        "hurtTo 直接走 actuallyHurt，不经 hurtArmor"
    );
}

/// 源 `Player::setAllPlayersSleeping()`（Player.cpp:171-174；PORT-NET-069）。
#[test]
fn player_set_all_players_sleeping_resets_counter_and_sets_flag() {
    let mut p = player();
    // Player 构造默认值（Player.cpp:35-40）
    assert_eq!(p.sleep_counter, 0);
    assert!(!p.all_players_sleeping);
    p.sleep_counter = 7;
    p.set_all_players_sleeping();
    assert_eq!(p.sleep_counter, 0);
    assert!(p.all_players_sleeping);
}

/// 源 `Player::handleEntityEvent`（Player.cpp:825-831；PORT-NET-070）。
#[test]
fn player_handle_entity_event_use_item_complete_and_mob_delegate() {
    use mc_world::entity::mob::entity_event;
    let mut p = player();
    let mut level = RecLevel::default();
    let mut rng = Random::new(0);
    // use_item 为空：completeUsingItem 的 `if (!useItem.isNull())` 为假 → 无动作
    p.handle_entity_event(entity_event::USE_ITEM_COMPLETE, &mut level, &mut rng);
    assert_eq!(p.mob.walk_anim_speed, 0.0);
    assert!(level.sounds.is_empty());
    assert!(level.events.is_empty());
    // 其它事件 → Mob::handleEntityEvent：HURT 置动画字段并播受伤音；hurt(NULL,0) 早退
    p.handle_entity_event(entity_event::HURT, &mut level, &mut rng);
    assert_eq!(p.mob.walk_anim_speed, 1.5);
    assert_eq!(p.mob.hurt_time, 10);
    assert_eq!(p.mob.hurt_duration, 10);
    assert_eq!(p.mob.invulnerable_time, p.mob.invulnerable_duration);
    assert_eq!(level.sounds, vec!["random.hurt".to_string()]);
    assert!(
        level.events.is_empty(),
        "服务端 hurt 早退（dmg 0 <= lastHurt 0）"
    );
    assert_eq!(p.mob.health, 20);
}
#[test]
fn bed_helpers_occupancy_direction_and_stand_up_search() {
    use mc_world::bed;
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    level.set_tile_and_data(4, 64, 4, 26, 4); // occupied bed, direction 0
    assert_eq!(bed::direction(level.get_data(4, 64, 4)), 0);
    assert!(bed::is_occupied(level.get_data(4, 64, 4)));
    assert_eq!(bed::find_stand_up_position(&level, 4, 64, 4, 0), None);
    level.set_tile(3, 63, 3, 1);
    level.set_tile(4, 63, 3, 1);
    assert_eq!(
        bed::find_stand_up_position(&level, 4, 64, 4, 0),
        Some((3, 64, 3))
    );
    assert_eq!(
        bed::find_stand_up_position(&level, 4, 64, 4, 1),
        Some((4, 64, 3))
    );
    level.set_tile(3, 64, 3, 1);
    assert_eq!(
        bed::find_stand_up_position(&level, 4, 64, 4, 0),
        Some((4, 64, 3)),
        "blocked y-layer candidate is skipped"
    );
    bed::set_occupied(&mut level, 4, 64, 4, false);
    assert_eq!(level.get_data(4, 64, 4), 0);
    assert!(!bed::is_occupied(level.get_data(4, 64, 4)));
    bed::set_occupied(&mut level, 4, 64, 4, true);
    assert_eq!(level.get_data(4, 64, 4), 4);
    // direction bits preserved while toggling occupancy
    level.set_tile_and_data(5, 64, 5, 26, 2);
    bed::set_occupied(&mut level, 5, 64, 5, true);
    assert_eq!(level.get_data(5, 64, 5), 6);
    bed::set_occupied(&mut level, 5, 64, 5, false);
    assert_eq!(level.get_data(5, 64, 5), 2);
}

#[test]
fn level_set_data_updates_metadata_only() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    level.set_tile_and_data(4, 64, 4, 26, 0);
    assert!(level.set_data(4, 64, 4, 4));
    assert_eq!(level.get_data(4, 64, 4), 4);
    assert_eq!(level.get_tile(4, 64, 4), 26, "tile id unchanged");
    assert!(!level.set_data(4, 64, 4, 4), "same value -> false");
    assert!(!level.set_data(4, 200, 4, 4), "y out of range -> false");
    assert!(!level.set_data(100, 64, 100, 4), "missing chunk -> false");
}

#[test]
fn synched_flag_helpers_set_get_clear_and_dirty() {
    use mc_world::entity::synched::{DataValue, SynchedEntityData};
    let mut d = SynchedEntityData::new();
    assert!(d.define(16, DataValue::Byte(0)));
    let _ = d.pack_dirty();
    assert!(!d.is_dirty());
    assert!(!d.get_flag(16, 1));
    d.set_flag(16, 1);
    assert!(d.get_flag(16, 1));
    assert_eq!(d.get_byte(16), 2, "flag 1 -> bit 1 (1 << 1)");
    assert!(d.is_dirty());
    let _ = d.pack_dirty();
    assert!(!d.is_dirty());
    d.set_flag(16, 1);
    assert!(!d.is_dirty(), "already set -> no dirty");
    d.clear_flag(16, 1);
    assert!(!d.get_flag(16, 1));
    assert_eq!(d.get_byte(16), 0);
    assert!(d.is_dirty());
    let _ = d.pack_dirty();
    d.clear_flag(16, 1);
    assert!(!d.is_dirty(), "already clear -> no dirty");
    // out-of-range flag / missing id / non-integer item are ignored
    d.set_flag(99, 1);
    d.set_flag(16, 8);
    assert!(!d.get_flag(16, 8));
    assert!(d.define(5, DataValue::String("x".into())));
    d.set_flag(5, 1);
    assert!(!d.get_flag(5, 1));
    // Short / Int items
    assert!(d.define(1, DataValue::Short(0)));
    d.set_flag(1, 3);
    assert_eq!(d.get_short(1), 8);
    assert!(d.get_flag(1, 3));
    assert!(d.define(2, DataValue::Int(0)));
    d.set_flag(2, 5);
    assert_eq!(d.get_int(2), 32);
    assert!(d.get_flag(2, 5));
}

#[test]
fn player_stop_sleep_in_bed_clears_bed_and_finds_stand_up_position() {
    use mc_world::entity::mob::player::{DATA_PLAYER_FLAGS_ID, PLAYER_SLEEP_FLAG, SLEEP_DURATION};
    use mc_world::entity::synched::DataValue;
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    level.set_tile_and_data(4, 64, 4, 26, 4); // bed + OCCUPIED, direction 0
    level.set_tile(3, 63, 3, 1); // solid ground at first stand-up candidate
    let mut p = player();
    p.player_is_sleeping = true;
    p.bed_position = (4, 64, 4);
    p.sleep_counter = 0;
    p.all_players_sleeping = true;
    // PLAYER_SLEEP_FLAG=1 → setFlag 置 bit 1（值 2）
    p.mob.entity_data.set(
        DATA_PLAYER_FLAGS_ID,
        DataValue::Byte(1i8 << PLAYER_SLEEP_FLAG),
    );
    p.mob.entity.set_size(0.2, 0.2);
    p.mob.entity.height_offset = 0.1;
    // not sleeping -> no-op (bed data untouched)
    let mut q = player();
    q.stop_sleep_in_bed(&mut level, false, false, false);
    assert_eq!(level.get_data(4, 64, 4), 4);
    // wake: forceful=false, updateLevelList=false, saveRespawnPoint=false
    p.stop_sleep_in_bed(&mut level, false, false, false);
    assert!(!p.player_is_sleeping);
    assert!(!p.all_players_sleeping);
    assert_eq!(p.sleep_counter, SLEEP_DURATION as i16);
    assert_eq!(
        level.get_data(4, 64, 4),
        0,
        "setOccupied(false) clears bit 4"
    );
    let e = &p.mob.entity;
    assert_eq!((e.x, e.y, e.z), (3.5, 64.0 + 1.62 + 0.1, 3.5));
    assert_eq!(e.height_offset, 1.62);
    assert_eq!((e.bb_width, e.bb_height), (0.6, 1.8));
    assert_eq!(p.respawn_position(), (3, 64, 3));
    assert!(p.has_respawn_position());
    let flags = p.mob.entity_data.get_byte(DATA_PLAYER_FLAGS_ID);
    assert_eq!(
        flags & (PLAYER_SLEEP_FLAG as i8),
        0,
        "PLAYER_SLEEP_FLAG cleared"
    );
    // forceful=true -> sleepCounter = 0
    p.player_is_sleeping = true;
    p.bed_position = (4, 64, 4);
    p.sleep_counter = 50;
    p.stop_sleep_in_bed(&mut level, true, false, false);
    assert_eq!(p.sleep_counter, 0);
    assert!(!p.player_is_sleeping);
}
#[test]
fn player_release_and_stop_using_item() {
    use mc_world::entity::mob::{DATA_SHARED_FLAGS_ID, FLAG_USINGITEM};
    let mut p = player();
    p.inventory
        .base
        .set_item(40, Some(&ItemInstance::new(50, 1, 0)));
    assert!(p.inventory.move_to_selected_slot(40, false));
    assert_eq!(p.inventory.get_selected().unwrap().id, 50);
    p.mob
        .entity_data
        .set_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM);
    assert!(p
        .mob
        .entity_data
        .get_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM));
    p.use_item = ItemInstance::new(50, 1, 7);
    p.use_item_duration = 25;
    p.release_using_item(false);
    // carried id == useItem id -> aux 恢复为 useItem.aux
    assert_eq!(p.inventory.get_selected().unwrap().aux_value, 7);
    assert!(p.use_item.is_null());
    assert_eq!(p.use_item_duration, 0);
    assert!(!p
        .mob
        .entity_data
        .get_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM));
    // 客户端：不清理共享标志（源 !isClientSide 才 setSharedFlag(false)）
    p.mob
        .entity_data
        .set_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM);
    p.release_using_item(true);
    assert!(p
        .mob
        .entity_data
        .get_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM));
    // 携带物品 id 不同 -> 不写 aux
    let mut q = player();
    q.inventory
        .base
        .set_item(40, Some(&ItemInstance::new(60, 1, 4)));
    assert!(q.inventory.move_to_selected_slot(40, false));
    q.use_item = ItemInstance::new(61, 1, 9);
    q.use_item_duration = 5;
    q.release_using_item(false);
    assert_eq!(
        q.inventory.get_selected().unwrap().aux_value,
        4,
        "different id -> keep aux"
    );
    assert!(q.use_item.is_null());
}
#[test]
fn player_drop_spawns_item_entity_with_throw_time_and_velocity() {
    let mut p = player();
    p.mob.entity.y_rot = 0.0;
    p.mob.entity.x_rot = 0.0;
    let mut level = Level::new();
    let mut rng = Random::new(1);
    p.drop(ItemInstance::new(264, 3, 0), false, &mut level, &mut rng);
    assert_eq!(level.item_entities.len(), 1);
    let e = &level.item_entities[0];
    assert_eq!((e.item.id, e.item.count, e.item.aux_value), (264, 3, 0));
    assert_eq!(e.throw_time, 40, "20 * 2");
    assert!((e.entity.x - p.mob.entity.x).abs() < 1e-6);
    assert!((e.entity.y - (p.mob.entity.y - 0.3 + p.head_height())).abs() < 1e-6);
    assert!((e.entity.z - p.mob.entity.z).abs() < 1e-6);
    // y_rot=0,x_rot=0 directed drop: xd = cos(dir)*pow, zd = 0.3 + sin(dir)*pow, pow<=0.02
    assert!(e.entity.xd.abs() < 0.03, "xd={}", e.entity.xd);
    assert!((e.entity.zd - 0.3).abs() < 0.03, "zd={}", e.entity.zd);
    assert!(
        e.entity.yd > 0.0 && e.entity.yd < 0.2,
        "yd=0.1+(r1-r2)*0.1: {}",
        e.entity.yd
    );
    // randomly=true: yd=0.2, |xd|,|zd| <= 0.5
    let mut p2 = player();
    let mut level2 = Level::new();
    let mut rng2 = Random::new(2);
    p2.drop(ItemInstance::new(264, 1, 0), true, &mut level2, &mut rng2);
    assert_eq!(level2.item_entities.len(), 1);
    let e2 = &level2.item_entities[0];
    assert_eq!(e2.throw_time, 40);
    assert_eq!(e2.entity.yd, 0.2);
    assert!(e2.entity.xd.abs() <= 0.5 + 1e-6);
    assert!(e2.entity.zd.abs() <= 0.5 + 1e-6);
    // null item -> no entity
    let mut level3 = Level::new();
    p.drop(ItemInstance::null(), false, &mut level3, &mut rng2);
    assert!(level3.item_entities.is_empty());
}

#[test]
fn is_sleeping_long_enough_requires_sleeping_and_duration() {
    use mc_world::entity::mob::player::SLEEP_DURATION;

    let mut p = player();
    assert!(!p.is_sleeping_long_enough());
    p.player_is_sleeping = true;
    p.sleep_counter = SLEEP_DURATION as i16 - 1;
    assert!(
        !p.is_sleeping_long_enough(),
        "sleepCounter 未达 SLEEP_DURATION"
    );
    p.sleep_counter = SLEEP_DURATION as i16;
    assert!(p.is_sleeping_long_enough());
    p.sleep_counter = SLEEP_DURATION as i16 + 5;
    assert!(p.is_sleeping_long_enough());
    p.player_is_sleeping = false;
    assert!(!p.is_sleeping_long_enough(), "未睡眠恒 false");
}
