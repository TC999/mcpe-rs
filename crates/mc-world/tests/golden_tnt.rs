//! TNT 测试（PORT-NET-091）：PrimedTnt 实体 / TntTile（use/destroy/wasExploded） /
//! Explosion::finalize_explosion 的 wasExploded 钩子 / Level::tick_primed_tnts。
//!
//! 对拍基准：PrimedTnt.cpp:6-87、TntTile.h:15-70、Explosion.cpp:116-166。

use mc_core::nbt::Tag;
use mc_core::random::Random;
use mc_world::entity::mob::player::Player;
use mc_world::entity::mob::NoMobLevel;
use mc_world::entity::primed_tnt::{PrimedTnt, PRIMED_TNT_ENTITY_TYPE, PRIMED_TNT_LIFE};
use mc_world::entity::EntityIdCounter;
use mc_world::explosion::Explosion;
use mc_world::item_instance::ItemInstance;
use mc_world::level::Level;
use mc_world::tile_tnt;
use std::collections::BTreeMap;

fn flat_level() -> Level {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    for x in 0..16 {
        for z in 0..16 {
            level.set_tile(x, 63, z, 1);
        }
    }
    level
}

#[test]
fn primed_tnt_constructor_defaults_and_motion() {
    mc_core::mth::init_mth();
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(5);
    let tnt = PrimedTnt::new_at(&counter, 1.5, 64.0, 2.5, &mut rng);
    assert_eq!(tnt.entity.entity_type, PRIMED_TNT_ENTITY_TYPE);
    assert_eq!(tnt.entity.entity_type, 65);
    assert_eq!(tnt.life, PRIMED_TNT_LIFE);
    assert_eq!(tnt.life, 80);
    assert!(tnt.entity.blocks_building, "blocksBuilding true");
    assert_eq!((tnt.entity.bb_width, tnt.entity.bb_height), (0.98, 0.98));
    assert_eq!(tnt.entity.height_offset, tnt.entity.bb_height / 2.0);
    assert!(!tnt.entity.make_step_sound, "makeStepSound false");
    assert_eq!((tnt.entity.x, tnt.entity.y, tnt.entity.z), (1.5, 64.0, 2.5));
    assert_eq!(
        (tnt.entity.xo, tnt.entity.yo, tnt.entity.zo),
        (1.5, 64.0, 2.5)
    );
    assert!(tnt.is_pickable(), "!removed");
    let mut rng2 = Random::new(5);
    let rot = rng2.next_float() * mc_core::mth::PI * 2.0;
    assert_eq!(
        tnt.entity.xd,
        mc_core::mth::sin(rot * mc_core::mth::DEGRAD) * -0.02
    );
    assert_eq!(tnt.entity.yd, 0.2);
    assert_eq!(
        tnt.entity.zd,
        mc_core::mth::cos(rot * mc_core::mth::DEGRAD) * -0.02
    );
    // 默认构造（存档读取用）
    let d = PrimedTnt::new_default(&counter);
    assert_eq!(d.life, 80);
    assert_eq!(d.entity.entity_type, 65);
    assert_eq!((d.entity.bb_width, d.entity.bb_height), (0.98, 0.98));
}

#[test]
fn primed_tnt_tick_gravity_and_fuse_explosion_server() {
    mc_core::mth::init_mth();
    let mut level = flat_level();
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(0);
    let mut tnt = PrimedTnt::new_at(&counter, 8.5, 65.0, 8.5, &mut rng);
    tnt.life = 1;
    let before_yd = tnt.entity.yd;
    let mut ml = NoMobLevel;
    tnt.tick(&mut level, &mut ml, &mut rng);
    assert!(tnt.entity.removed, "life<=0 → remove");
    assert_eq!(tnt.life, 0);
    assert!(tnt.entity.yd < before_yd, "gravity applies");
    let cleared = (4..13).any(|x| (4..13).any(|z| level.get_tile(x, 63, z) == 0));
    assert!(cleared, "r=3.1 explosion should clear floor blocks");
}

#[test]
fn primed_tnt_tick_on_client_does_not_explode() {
    mc_core::mth::init_mth();
    let mut level = flat_level();
    level.is_client_side = true;
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(0);
    let mut tnt = PrimedTnt::new_at(&counter, 8.5, 65.0, 8.5, &mut rng);
    tnt.life = 1;
    let mut ml = NoMobLevel;
    tnt.tick(&mut level, &mut ml, &mut rng);
    assert!(
        !tnt.entity.removed,
        "client keeps entity (源 !isClientSide 守卫)"
    );
    assert_eq!(tnt.life, 0);
    assert!(
        (0..16).all(|x| (0..16).all(|z| level.get_tile(x, 63, z) == 1)),
        "client does not explode blocks"
    );
}

#[test]
fn primed_tnt_nbt_fuse_roundtrip() {
    let counter = EntityIdCounter::new();
    let mut tnt = PrimedTnt::new_default(&counter);
    tnt.life = 37;
    let mut tag = BTreeMap::new();
    tnt.add_additional_save_data(&mut tag);
    assert_eq!(tag.get("Fuse"), Some(&Tag::Byte(37)));
    let mut loaded = PrimedTnt::new_default(&counter);
    loaded.read_additional_save_data(&tag);
    assert_eq!(loaded.life, 37);
}

#[test]
fn tnt_tile_destroy_ignites_only_with_explode_bit_on_server() {
    mc_core::mth::init_mth();
    let mut level = flat_level();
    let mut rng = Random::new(1);
    tile_tnt::destroy(&mut level, 4, 64, 4, 0, &mut rng);
    assert!(level.primed_tnts.is_empty(), "no EXPLODE_BIT → nothing");
    tile_tnt::destroy(&mut level, 4, 64, 4, tile_tnt::EXPLODE_BIT, &mut rng);
    assert_eq!(level.primed_tnts.len(), 1);
    let t = &level.primed_tnts[0];
    assert_eq!((t.entity.x, t.entity.y, t.entity.z), (4.5, 64.5, 4.5));
    assert_eq!(t.life, PRIMED_TNT_LIFE);
    // 客户端侧不生成（源 `if (level->isClientSide) return;`）
    let mut client = flat_level();
    client.is_client_side = true;
    tile_tnt::destroy(&mut client, 4, 64, 4, tile_tnt::EXPLODE_BIT, &mut rng);
    assert!(client.primed_tnts.is_empty());
}

#[test]
fn tnt_tile_use_requires_flint_and_steel_and_sets_air() {
    mc_core::mth::init_mth();
    let mut level = flat_level();
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(1);
    let p = Player::new(&counter, &mut rng, false, (0, 64, 0));
    level.add_player(p);
    level.set_tile(4, 64, 4, tile_tnt::TNT_TILE_ID);
    let mut tnt_rng = Random::new(2);
    // 空手 → false，TNT 保留
    assert!(!tile_tnt::use_tile(&mut level, 4, 64, 4, 0, &mut tnt_rng));
    assert_eq!(level.get_tile(4, 64, 4), 46);
    assert!(level.primed_tnts.is_empty());
    // 打火石（259）→ hurt(1) + destroy + setTile 0
    level.entities[0]
        .inventory
        .base
        .set_item(40, Some(&ItemInstance::new(259, 1, 0)));
    assert!(level.entities[0].inventory.move_to_selected_slot(40, false));
    assert!(tile_tnt::use_tile(&mut level, 4, 64, 4, 0, &mut tnt_rng));
    assert_eq!(level.get_tile(4, 64, 4), 0);
    assert_eq!(level.primed_tnts.len(), 1);
    assert_eq!(level.primed_tnts[0].entity.x, 4.5);
    assert_eq!(
        level.entities[0]
            .inventory
            .get_selected()
            .unwrap()
            .aux_value,
        1
    );
}

#[test]
fn explosion_finalize_triggers_tnt_was_exploded() {
    mc_core::mth::init_mth();
    let mut level = flat_level();
    level.set_tile(8, 64, 8, tile_tnt::TNT_TILE_ID);
    let mut e = Explosion::new(8.5, 64.5, 8.5, 4.0);
    e.insert_to_blow(8, 64, 8);
    let mut rng = Random::new(0);
    e.finalize_explosion(&mut level, &mut rng);
    assert_eq!(level.get_tile(8, 64, 8), 0);
    assert_eq!(level.primed_tnts.len(), 1, "TntTile.wasExploded");
    let t = &level.primed_tnts[0];
    assert_eq!((t.entity.x, t.entity.y, t.entity.z), (8.5, 64.5, 8.5));
    assert!((10..30).contains(&t.life), "life = nextInt(80/4) + 80/8");
    // 客户端侧 finalize 不生成 TNT
    let mut client = flat_level();
    client.is_client_side = true;
    client.set_tile(8, 64, 8, tile_tnt::TNT_TILE_ID);
    let mut e2 = Explosion::new(8.5, 64.5, 8.5, 4.0);
    e2.insert_to_blow(8, 64, 8);
    e2.finalize_explosion(&mut client, &mut rng);
    assert!(client.primed_tnts.is_empty());
}

#[test]
fn level_tick_primed_tnts_counts_down_and_explodes() {
    mc_core::mth::init_mth();
    let mut level = flat_level();
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(0);
    let mut tnt = PrimedTnt::new_at(&counter, 8.5, 64.5, 8.5, &mut rng);
    tnt.life = 2;
    level.add_primed_tnt(tnt);
    let mut ml = NoMobLevel;
    level.tick_primed_tnts(&mut rng, &mut ml);
    assert_eq!(level.primed_tnts.len(), 1);
    assert_eq!(level.primed_tnts[0].life, 1);
    level.tick_primed_tnts(&mut rng, &mut ml);
    assert!(level.primed_tnts.is_empty(), "fuse expired → removed");
    let cleared = (4..13).any(|x| (4..13).any(|z| level.get_tile(x, 63, z) == 0));
    assert!(cleared, "explosion executes");
}
