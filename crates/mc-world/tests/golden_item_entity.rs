//! ItemEntity 测试（PORT-WORLD-046）：物理/拾取/存档。
//!
//! 对拍基准：ItemEntity.cpp:10-211。

use mc_core::random::Random;
use mc_world::entity::item::{can_pickup, ItemEntity, ITEM_ENTITY_TYPE, ITEM_LIFETIME};
use mc_world::entity::Entity;
use mc_world::entity::EntityIdCounter;
use mc_world::item_instance::ItemInstance;
use mc_world::level::Level;
use std::collections::BTreeMap;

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

fn make_item(_level: &Level, random: &mut Random) -> ItemEntity {
    let e = Entity::new(&EntityIdCounter::new());
    let item = ItemInstance::new(1, 3, 0);
    ItemEntity::new_at(e, 8.5, 70.0, 8.5, item, random)
}

#[test]
fn constructor_defaults_match_source() {
    let mut rng = Random::new(1);
    let world = flat_world();
    let it = make_item(&world, &mut rng);
    assert_eq!(it.type_id(), ITEM_ENTITY_TYPE);
    assert_eq!(it.health, 5);
    assert_eq!(it.age, 0);
    assert_eq!(it.life_time, ITEM_LIFETIME);
    assert_eq!(it.item.count, 3);
    assert_eq!(it.entity.bb_width, 0.25);
    assert_eq!(it.entity.bb_height, 0.25);
    assert!((it.entity.height_offset - 0.125).abs() < 1e-6);
    assert_eq!(it.entity.yd, 0.2);
    assert!(!it.entity.make_step_sound);
    assert!(it.is_item_entity());
}

#[test]
fn item_falls_and_lands_on_ground() {
    let mut world = flat_world();
    let mut rng = Random::new(2);
    let e = Entity::new(&EntityIdCounter::new());
    let mut item = ItemEntity::new_at(e, 8.5, 70.0, 8.5, ItemInstance::new(1, 1, 0), &mut rng);
    for _ in 0..100 {
        item.tick(&world, &mut rng);
    }
    assert!(item.entity.on_ground, "落地");
    assert!(
        (item.entity.bb.y0 - 64.0).abs() < 0.2,
        "停在地表上方 bb.y0={}",
        item.entity.bb.y0
    );
    assert!(item.entity.y < 65.0);
    let _ = &mut world;
}

#[test]
fn item_despawns_after_lifetime() {
    let world = flat_world();
    let mut rng = Random::new(3);
    let e = Entity::new(&EntityIdCounter::new());
    let mut item = ItemEntity::new_at(e, 8.5, 64.5, 8.5, ItemInstance::new(1, 1, 0), &mut rng);
    item.life_time = 10;
    for _ in 0..9 {
        item.tick(&world, &mut rng);
        assert!(!item.entity.removed);
    }
    item.tick(&world, &mut rng);
    assert!(item.entity.removed, "age >= lifeTime → remove");
}

#[test]
fn item_hurt_removes_at_zero_health() {
    let mut rng = Random::new(4);
    let e = Entity::new(&EntityIdCounter::new());
    let mut item = ItemEntity::new_at(e, 8.5, 70.0, 8.5, ItemInstance::new(1, 1, 0), &mut rng);
    item.hurt(2);
    assert_eq!(item.health, 3);
    assert!(!item.entity.removed);
    item.hurt(3);
    assert!(item.entity.removed, "health<=0 → remove");
}

#[test]
fn player_touch_adds_item_and_removes_entity() {
    let mut rng = Random::new(5);
    let e = Entity::new(&EntityIdCounter::new());
    let mut item = ItemEntity::new_at(e, 8.5, 70.0, 8.5, ItemInstance::new(1, 2, 0), &mut rng);
    let mut added = None;
    let picked = item.player_touch(false, true, |it| {
        added = Some((it.id, it.count));
        true
    });
    assert!(picked);
    assert_eq!(added, Some((1, 2)));
    assert!(item.entity.removed);
}

#[test]
fn player_touch_respects_client_side_and_throw_time() {
    let mut rng = Random::new(6);
    let e = Entity::new(&EntityIdCounter::new());
    let mut item = ItemEntity::new_at(e, 8.5, 70.0, 8.5, ItemInstance::new(1, 1, 0), &mut rng);
    assert!(!item.player_touch(true, true, |_| true), "客户端不拾取");
    item.throw_time = 10;
    assert!(
        !item.player_touch(false, true, |_| true),
        "throwTime>0 不拾取"
    );
    assert!(!item.entity.removed);
}

#[test]
fn pickup_aabb_test_grows_xz_by_one() {
    let pb = mc_world::phys::AABB::new(8.0, 64.0, 8.0, 8.6, 65.8, 8.6);
    let item_near = mc_world::phys::AABB::new(9.4, 64.0, 8.2, 9.65, 64.25, 8.45);
    let item_far = mc_world::phys::AABB::new(12.0, 64.0, 8.2, 12.25, 64.25, 8.45);
    assert!(can_pickup(&pb, &item_near));
    assert!(!can_pickup(&pb, &item_far));
}

#[test]
fn item_nbt_roundtrip() {
    let mut rng = Random::new(7);
    let e = Entity::new(&EntityIdCounter::new());
    let mut item = ItemEntity::new_at(e, 8.5, 70.0, 8.5, ItemInstance::new(4, 7, 2), &mut rng);
    item.age = 123;
    item.health = 4;
    let mut tag = BTreeMap::new();
    item.add_additional_save_data(&mut tag);
    assert_eq!(tag.get("Age"), Some(&mc_core::nbt::Tag::Short(123)));
    assert_eq!(tag.get("Health"), Some(&mc_core::nbt::Tag::Short(4)));
    let mut loaded = item.clone();
    loaded.age = 0;
    loaded.health = 5;
    loaded.item = ItemInstance::null();
    loaded.read_additional_save_data(&tag);
    assert_eq!(loaded.age, 123);
    assert_eq!(loaded.health, 4);
    assert_eq!(loaded.item.id, 4);
    assert_eq!(loaded.item.count, 7);
    assert_eq!(loaded.item.aux(), 2);
}

#[test]
fn level_tick_spawns_and_picks_up_items() {
    let mut world = flat_world();
    let mut rng = Random::new(8);
    // 先放玩家到地表
    let counter = EntityIdCounter::new();
    let mut p = mc_world::entity::mob::player::Player::new(&counter, &mut rng, false, (8, 64, 8));
    p.mob
        .entity
        .set_pos(8.5, 64.0 + p.mob.entity.height_offset, 8.5);
    world.add_player(p);
    let idx = world.spawn_item(8.5, 65.0, 8.5, 1, 2, 0, &mut rng);
    assert_eq!(world.item_entities.len(), 1);
    for _ in 0..40 {
        world.tick_entities(&mut rng, &mut mc_world::entity::mob::NoMobLevel);
    }
    // 玩家重叠 → 拾取移除
    assert!(world.item_entities.is_empty(), "掉落物被拾取");
    let total = world.entities[0]
        .inventory
        .base
        .items
        .iter()
        .flatten()
        .filter(|i| i.id == 1)
        .map(|i| i.count)
        .sum::<i32>();
    assert!(total >= 2, "物品入包（实际 {total}）");
    let _ = idx;
}

// ---------- 变异测试 ----------

#[test]
fn mutation_gravity_is_004() {
    let world = flat_world();
    let mut rng = Random::new(9);
    let e = Entity::new(&EntityIdCounter::new());
    let mut item = ItemEntity::new_at(e, 8.5, 100.0, 8.5, ItemInstance::new(1, 1, 0), &mut rng);
    let yd0 = item.entity.yd;
    item.tick(&world, &mut rng);
    assert!(
        (item.entity.yd - (yd0 - 0.04) * 0.98).abs() < 1e-4,
        "每 tick yd -= 0.04 后乘 0.98"
    );
}

#[test]
fn mutation_lifetime_is_five_minutes() {
    assert_eq!(ITEM_LIFETIME, 6000, "5*60*20");
}
