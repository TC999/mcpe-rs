//! Level 主循环集成测试（PORT-WORLD-044 / 章程 S1 实机验收）。
//!
//! 对拍基准：Level.cpp:184-232/515-559/643-670/1330-1380/167-181、
//! Minecraft.cpp:508-602（tick 顺序）、SurvivalMode.cpp:19-98（破坏累积）。

use mc_core::random::Random;
use mc_world::chunk::ChunkData;
use mc_world::entity::mob::player::Player;
use mc_world::entity::EntityIdCounter;
use mc_world::game_mode::GameMode;
use mc_world::level::{
    in_world_bounds, local_x, survival_continue_destroy, survival_stop_destroy, Level, LEVEL_DEPTH,
    LEVEL_WIDTH,
};
use mc_world::phys::aabb::AABB;
use mc_world::travel_support::{check_in_lava_impl, check_in_water_impl};

fn flat_world() -> Level {
    let mut level = Level::new();
    for cx in 0..2 {
        for cz in 0..2 {
            let chunk = level.ensure_chunk(cx, cz);
            for x in 0..16 {
                for z in 0..16 {
                    for y in 0..64 {
                        let slot = ((x << 11) | (z << 7) | y) as usize;
                        chunk.data.blocks[slot] = 1; // stone
                    }
                }
            }
        }
    }
    level
}

fn new_player(level: &mut Level, x: f32, y: f32, z: f32) -> usize {
    let mut rng = Random::new(7);
    let counter = EntityIdCounter::new();
    let mut p = Player::new(&counter, &mut rng, true, (0, 64, 0));
    p.mob.entity.set_pos(x, y, z);
    level.add_player(p)
}

#[test]
fn level_get_tile_bounds_and_missing_chunk() {
    let level = flat_world();
    assert_eq!(level.get_tile(0, 63, 0), 1);
    assert_eq!(level.get_tile(0, 64, 0), 0, "地面以上是空气");
    assert_eq!(level.get_tile(0, -1, 0), 0, "y<0 → 0");
    assert_eq!(level.get_tile(0, 128, 0), 0, "y>=128 → 0");
    assert_eq!(level.get_tile(999, 63, 999), 0, "未加载区块 → 0");
    assert!(!level.has_chunk_at(0, 128, 0), "越界 hasChunkAt=false");
    assert!(level.has_chunk_at(0, 64, 0));
}

#[test]
fn level_set_tile_marks_unsaved_and_clears_data() {
    let mut level = flat_world();
    assert!(level.set_tile_and_data(3, 64, 3, 4, 7));
    assert_eq!(level.get_tile(3, 64, 3), 4);
    assert_eq!(level.get_data(3, 64, 3), 7);
    // setTile 清元数据（源 LevelChunk::setTile :119 data.set(...,0)）
    assert!(level.set_tile(3, 64, 3, 5));
    assert_eq!(level.get_tile(3, 64, 3), 5);
    assert_eq!(level.get_data(3, 64, 3), 0, "setTile 清空 data");
    // 同值 → false（源 :66-68 短路）
    assert!(!level.set_tile(3, 64, 3, 5));
    assert!(level.chunks.get(&(0, 0)).unwrap().unsaved);
}

#[test]
fn level_tick_advances_time_and_day_night() {
    // Mth sin/cos 是查表（PORT-CORE-002），必须先初始化
    mc_core::mth::init_mth();
    let mut level = Level::new();
    assert!(level.is_day());
    level.tick();
    assert_eq!(level.time, 1);
    // 源 getSkyDarken（Level.cpp:1163-1170）：td=(t+1)/19200-0.25 经 day-cycle 曲线，
    // br=1-(cos(td*2PI)*2+0.5) 钳 [0,0.8]，再 *11 取整。
    level.time = 4800; // 白天中心
    level.update_sky_darken();
    assert_eq!(level.sky_darken, 0, "白天暗化度 0");
    assert!(level.is_day());
    level.time = 12000; // 源 MIDDLE_OF_NIGHT_TIME
    level.update_sky_darken();
    assert_eq!(level.sky_darken, 8, "午夜暗化度 8（br 钳 0.8 → 8）");
    assert!(!level.is_day(), "午夜 isDay=false");
}

#[test]
fn level_add_player_registers_entity_in_chunk() {
    let mut level = flat_world();
    let idx = new_player(&mut level, 5.5, 65.0, 5.5);
    assert_eq!(idx, 0);
    let chunk = level.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.entities.count_entities(), 1, "玩家进区块实体段");
    assert_eq!(chunk.entities.entity_blocks[4].len(), 1, "y=65 → block 4");
}

#[test]
fn level_tick_entities_skips_removed() {
    let mut level = flat_world();
    new_player(&mut level, 5.5, 65.0, 5.5);
    let mut rng = Random::new(1);
    let before = level.entities[0].mob.entity.tick_count;
    level.tick_entities(&mut rng, &mut mc_world::entity::mob::NoMobLevel);
    assert_eq!(level.entities[0].mob.entity.tick_count, before + 1);
    level.entities[0].mob.entity.remove();
    let after = level.entities[0].mob.entity.tick_count;
    level.tick_entities(&mut rng, &mut mc_world::entity::mob::NoMobLevel);
    assert_eq!(
        level.entities[0].mob.entity.tick_count, after,
        "removed 实体不再 tick（源 :1358）"
    );
}

#[test]
fn level_nearest_player_respects_max_dist() {
    let mut level = flat_world();
    new_player(&mut level, 2.5, 65.0, 2.5);
    new_player(&mut level, 9.5, 65.0, 9.5);
    assert_eq!(level.get_nearest_player(2.0, 65.0, 2.0, 16.0), Some(0));
    assert_eq!(level.get_nearest_player(9.0, 65.0, 9.0, 16.0), Some(1));
    assert_eq!(
        level.get_nearest_player(100.0, 65.0, 100.0, 4.0),
        None,
        "超出半径 → None"
    );
    assert_eq!(
        level.get_nearest_player(100.0, 65.0, 100.0, -1.0),
        Some(1),
        "maxDist<0 表示不限（源 :175）"
    );
}

#[test]
fn survival_destroy_accumulates_then_breaks() {
    let mut level = flat_world();
    let gm = GameMode {
        creative: false,
        immutable_world: false,
    };
    // 石头 destroySpeed=1.5，空手速度 1/1.5 ≈ 0.667/tick → 2 tick 破坏
    let speed = 1.0 / 1.5;
    // 源 :47-54：首 tick 只记录目标，不累积（else 分支）
    assert!(!survival_continue_destroy(
        &mut level, &gm, speed, 0, 63, 0, 1
    ));
    assert_eq!(level.destroy_progress, 0.0, "首 tick 只设目标");
    assert_eq!(level.destroy_pos, Some((0, 63, 0)));
    assert!(!survival_continue_destroy(
        &mut level, &gm, speed, 0, 63, 0, 1
    ));
    assert!(level.destroy_progress > 0.0, "同目标第 2 tick 起累积");
    let mut broke = false;
    for _ in 0..10 {
        if survival_continue_destroy(&mut level, &gm, speed, 0, 63, 0, 1) {
            broke = true;
            break;
        }
    }
    assert!(broke, "累积到 1.0 后破坏");
    assert_eq!(level.get_tile(0, 63, 0), 0);
    assert_eq!(level.destroy_delay, 5, "破坏后 5 tick 冷却（源 :45）");
    survival_stop_destroy(&mut level);
    assert_eq!(level.destroy_progress, 0.0);
    assert_eq!(level.destroy_delay, 0);
}

#[test]
fn survival_destroy_switch_target_resets_progress() {
    let mut level = flat_world();
    let gm = GameMode {
        creative: false,
        immutable_world: false,
    };
    survival_continue_destroy(&mut level, &gm, 0.5, 0, 63, 0, 1);
    survival_continue_destroy(&mut level, &gm, 0.5, 0, 63, 0, 1);
    let p = level.destroy_progress;
    assert!(p > 0.0);
    // 换目标 → 进度清零（源 :47-54）
    survival_continue_destroy(&mut level, &gm, 0.5, 1, 63, 0, 1);
    assert_eq!(level.destroy_progress, 0.0);
    assert_eq!(level.destroy_pos, Some((1, 63, 0)));
}

#[test]
fn creative_destroy_is_instant() {
    let mut level = flat_world();
    let gm = GameMode {
        creative: true,
        immutable_world: false,
    };
    assert!(gm.destroy_block(&mut level, 0, 63, 0, 1));
    assert_eq!(level.get_tile(0, 63, 0), 0);
}

#[test]
fn water_and_lava_detection_matches_grow_rules() {
    let mut level = flat_world();
    level.set_tile(4, 64, 4, 8); // water
                                 // bb 覆盖 (4,64,4) 的水
    let bb = AABB::new(4.0, 63.5, 4.0, 5.0, 65.3, 5.0);
    assert!(
        check_in_water_impl(&level, &bb),
        "grow(0,-0.4,0) 仍覆盖水格"
    );
    // 高处 bb 不覆盖
    let bb_high = AABB::new(4.0, 70.0, 4.0, 5.0, 71.8, 5.0);
    assert!(!check_in_water_impl(&level, &bb_high));
    level.set_tile(6, 64, 6, 10); // lava
    let bb_lava = AABB::new(6.0, 63.5, 6.0, 7.0, 65.3, 7.0);
    assert!(check_in_lava_impl(&level, &bb_lava));
    assert!(!check_in_water_impl(&level, &bb_lava), "岩浆不算水");
}

#[test]
fn world_bounds_and_helpers() {
    assert!(in_world_bounds(0.0, 0.0));
    assert!(in_world_bounds(255.9, 255.9));
    assert!(!in_world_bounds(256.0, 0.0));
    assert!(!in_world_bounds(-0.1, 0.0));
    assert_eq!(LEVEL_WIDTH, 256);
    assert_eq!(LEVEL_DEPTH, 256);
    assert_eq!(local_x(-1), 15, "负数掩码");
    assert_eq!(local_x(17), 1);
}

// ---------- 变异测试 ----------

#[test]
fn mutation_tick_entities_advances_tick_count() {
    // 若 tick_entities 不递增 tickCount，日光灼烧/寿命逻辑全部失效
    let mut level = flat_world();
    new_player(&mut level, 5.5, 65.0, 5.5);
    let mut rng = Random::new(1);
    let before = level.entities[0].mob.entity.tick_count;
    level.tick_entities(&mut rng, &mut mc_world::entity::mob::NoMobLevel);
    assert_ne!(level.entities[0].mob.entity.tick_count, before);
}

#[test]
fn mutation_destroy_delay_blocks_progress() {
    // 冷却期间不累积（源 :20-23 直接 return）
    let mut level = flat_world();
    let gm = GameMode {
        creative: false,
        immutable_world: false,
    };
    level.destroy_delay = 3;
    survival_continue_destroy(&mut level, &gm, 1.0, 0, 63, 0, 1);
    assert_eq!(level.destroy_progress, 0.0);
    assert_eq!(level.destroy_delay, 2);
}

#[test]
fn mutation_is_day_threshold_is_four() {
    let mut level = Level::new();
    level.sky_darken = 3;
    assert!(level.is_day());
    level.sky_darken = 4;
    assert!(!level.is_day(), "skyDarken>=4 不算白天（源 :842）");
}

#[test]
fn mutation_set_tile_out_of_range_rejected() {
    let mut level = flat_world();
    assert!(!level.set_tile(0, 128, 0, 1), "y>=128 拒绝");
    assert!(!level.set_tile(0, -1, 0, 1), "y<0 拒绝");
    assert!(!level.set_tile(999, 64, 999, 1), "未加载区块拒绝");
}

#[test]
fn mutation_chunk_entity_block_boundaries() {
    // y=0 → block 0；y=127 → block 7（源 yc 钳制）
    let mut level = flat_world();
    new_player(&mut level, 1.5, 0.0, 1.5);
    new_player(&mut level, 1.5, 127.0, 1.5);
    let chunk = level.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.entities.entity_blocks[0].len(), 1);
    assert_eq!(chunk.entities.entity_blocks[7].len(), 1);
}

#[test]
fn chunk_data_layout_roundtrip_via_level() {
    // Level 的方块访问与 ChunkData 布局一致（x<<11 | z<<7 | y）
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(15, 127, 15, 42));
    let c = level.chunks.get(&(0, 0)).unwrap();
    let expect: ChunkData = c.data.clone();
    assert_eq!(expect.blocks[((15 << 11) | (15 << 7) | 127) as usize], 42);
}

/// 源 `Level::inRange`（Level.cpp:2224-2227；PORT-NET-060）。
#[test]
fn level_in_range_boundaries() {
    let level = Level::new();
    assert!(level.in_range(0, 0, 0));
    assert!(level.in_range(255, 127, 255));
    assert!(!level.in_range(256, 0, 0));
    assert!(!level.in_range(-1, 0, 0));
    assert!(!level.in_range(0, 128, 0));
    assert!(!level.in_range(0, -1, 0));
    assert!(!level.in_range(0, 0, 256));
    assert!(!level.in_range(0, 0, -1));
}

/// 源 `Level::getSharedSpawnPos`（Level.cpp:2035-2037）/`setSpawnPos`（:2039-2041）；
/// 默认与 `LevelData::new`（LevelData.cpp:3-20）一致：128/64/128。
#[test]
fn level_shared_spawn_pos_default_and_set() {
    let mut level = Level::new();
    assert_eq!(level.shared_spawn_pos(), (128, 64, 128));
    level.set_spawn_pos(10, 70, 20);
    assert_eq!(level.shared_spawn_pos(), (10, 70, 20));
    assert_eq!((level.spawn_x, level.spawn_y, level.spawn_z), (10, 70, 20));
}

/// 源 SurvivalMode.cpp:83-88 / CreativeMode.cpp:51-55（PORT-NET-061）。
#[test]
fn game_mode_init_abilities_survival_and_creative() {
    let mut a = mc_world::entity::mob::player::Abilities {
        flying: true,
        mayfly: true,
        instabuild: true,
        invulnerable: true,
    };
    GameMode {
        creative: false,
        immutable_world: false,
    }
    .init_abilities(&mut a);
    assert!(!a.flying && !a.mayfly && !a.instabuild && !a.invulnerable);

    let mut a = mc_world::entity::mob::player::Abilities::default();
    GameMode {
        creative: true,
        immutable_world: false,
    }
    .init_abilities(&mut a);
    assert!(a.mayfly && a.instabuild && a.invulnerable);
    assert!(!a.flying, "CreativeMode::initAbilities 不触碰 flying");

    // flying 已为 true 时创造模式不重置它（源不赋值）
    let mut a = mc_world::entity::mob::player::Abilities {
        flying: true,
        ..Default::default()
    };
    GameMode {
        creative: true,
        immutable_world: false,
    }
    .init_abilities(&mut a);
    assert!(a.flying);
}

/// Level 镜像 levelData 的 seed / generatorVersion（PORT-NET-061）。
#[test]
fn level_seed_and_generator_version_defaults() {
    let level = Level::new();
    assert_eq!(level.seed, 0);
    assert_eq!(level.generator_version, mc_core::consts::GENERATOR_VERSION);
    assert_eq!(mc_world::level_data::GameType::Default.as_int(), 0);
    assert_eq!(mc_world::level_data::GameType::Survival.as_int(), 1);
    assert_eq!(mc_world::level_data::GameType::Creative.as_int(), 2);
}

/// 源 `AdventureSettings::AdventureSettings()`（Level.cpp:2233-2241；PORT-NET-062）。
#[test]
fn level_adventure_settings_defaults() {
    let level = Level::new();
    let s = level.adventure_settings;
    assert!(s.do_tick_time);
    assert!(!s.no_pvp);
    assert!(!s.no_pvm);
    assert!(!s.no_mvp);
    assert!(!s.immutable_world);
    assert!(!s.show_name_tags);
}

/// 源 `Level::getEntity(int)`（Level.cpp:1032-1045；PORT-NET-064）。
#[test]
fn level_get_entity_mut_finds_players_mobs_and_items() {
    let mut level = Level::new();
    let mut rng = Random::new(3);
    let counter = EntityIdCounter::new();
    let z = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
    let zid = z.entity.entity_id;
    level.add_mob(z);
    let item = mc_world::entity::Entity::new(&counter);
    let iid = item.entity_id;
    let it = mc_world::entity::item::ItemEntity::new_at(
        item,
        0.5,
        65.0,
        0.5,
        mc_world::item_instance::ItemInstance::new(1, 1, 0),
        &mut rng,
    );
    level.item_entities.push(it);
    let mut p = Player::new(&counter, &mut rng, false, (0, 64, 0));
    let pid = p.mob.entity.entity_id;
    p.owner = 7;
    level.add_player(p);
    // 按 players → mobs → item_entities 顺序查找
    assert_eq!(level.get_entity_mut(pid).map(|e| e.entity_id), Some(pid));
    assert_eq!(level.get_entity_mut(zid).map(|e| e.entity_id), Some(zid));
    assert_eq!(level.get_entity_mut(iid).map(|e| e.entity_id), Some(iid));
    assert!(level.get_entity_mut(9999).is_none());
    // 可变访问
    if let Some(e) = level.get_entity_mut(pid) {
        e.y = 70.0;
    }
    assert_eq!(level.entities[0].mob.entity.y, 70.0);
}

/// 源 `Entity::getEntityData()`（Entity.cpp:79-84 基类 NULL；Mob.cpp:1007-1012；PORT-NET-067）。
#[test]
fn level_get_entity_data_mut_finds_players_and_mobs_only() {
    let mut level = Level::new();
    let mut rng = Random::new(3);
    let counter = EntityIdCounter::new();
    let mut z = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
    z.entity.entity_id = 201;
    level.add_mob(z);
    let mut item = mc_world::entity::Entity::new(&counter);
    item.entity_id = 301;
    let it = mc_world::entity::item::ItemEntity::new_at(
        item,
        0.5,
        65.0,
        0.5,
        mc_world::item_instance::ItemInstance::new(1, 1, 0),
        &mut rng,
    );
    level.item_entities.push(it);
    let mut p = Player::new(&counter, &mut rng, false, (0, 64, 0));
    let pid = p.mob.entity.entity_id;
    p.owner = 7;
    level.add_player(p);
    // Player：定义项 0/1/16/17
    let data = level.get_entity_data_mut(pid).expect("player entity data");
    assert_eq!(data.get_short(1), 300);
    data.set(1, mc_world::entity::synched::DataValue::Short(77));
    assert_eq!(level.get_entity_data_mut(pid).unwrap().get_short(1), 77);
    // Mob
    assert_eq!(level.get_entity_data_mut(201).unwrap().get_byte(0), 0);
    // ItemEntity（基类 getEntityData NULL）与未命中 → None
    assert!(level.get_entity_data_mut(301).is_none());
    assert!(level.get_entity_data_mut(9999).is_none());
}
#[test]
fn level_remove_entity_marks_and_removes_really_remove_players() {
    use mc_world::entity::item::ItemEntity;
    use mc_world::item_instance::ItemInstance;
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(3);
    let mut p1 = Player::new(&counter, &mut rng, false, (0, 64, 0));
    p1.mob.entity.entity_id = 50;
    p1.mob.entity.set_pos(2.5, 65.0, 2.5);
    level.add_player(p1);
    let mut p2 = Player::new(&counter, &mut rng, false, (0, 64, 0));
    p2.mob.entity.entity_id = 51;
    p2.mob.entity.set_pos(4.5, 65.0, 4.5);
    p2.mob.entity.really_remove_if_player = true;
    level.add_player(p2);
    let mut mob = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
    mob.entity.entity_id = 201;
    level.add_mob(mob);
    let mut item_e = mc_world::entity::Entity::new(&counter);
    item_e.entity_id = 301;
    let it = ItemEntity::new_at(item_e, 0.5, 65.0, 0.5, ItemInstance::new(1, 1, 0), &mut rng);
    level.item_entities.push(it);
    // unknown -> false
    assert!(!level.remove_entity(999));
    // player without really flag -> removed=true, stays in list
    assert!(level.remove_entity(50));
    assert!(level
        .entities
        .iter()
        .any(|p| p.mob.entity.entity_id == 50 && p.mob.entity.removed));
    // mob -> removed=true (stays in list)
    assert!(level.remove_entity(201));
    assert!(level.mobs[0].entity.removed);
    // item -> removed=true
    assert!(level.remove_entity(301));
    assert!(level.item_entities[0].entity.removed);
    // really_remove_if_player player -> removed from players + chunk entity segment
    let before_count = level.chunks.get(&(0, 0)).unwrap().entities.count_entities();
    assert!(level.remove_entity(51));
    assert!(!level.entities.iter().any(|p| p.mob.entity.entity_id == 51));
    let after_count = level.chunks.get(&(0, 0)).unwrap().entities.count_entities();
    assert_eq!(
        after_count,
        before_count - 1,
        "chunk entity segment entry removed"
    );
}
#[test]
fn level_tile_entity_lazy_create_set_and_remove() {
    use mc_world::storage::entities_dat::StoredTileEntity;
    use mc_world::tile_entity::chest::ChestTileEntity;
    use mc_world::tile_entity::sign::SignTileEntity;
    let mut level = Level::new();
    // 无区块 -> get None / mut None；set false；remove None
    assert!(level.get_tile_entity(1, 64, 2).is_none());
    assert!(level.get_tile_entity_mut(1, 64, 2).is_none());
    assert!(!level.set_tile_entity(
        1,
        64,
        2,
        StoredTileEntity::Sign(Box::new(SignTileEntity::new()))
    ));
    assert!(level.remove_tile_entity(1, 64, 2).is_none());
    level.ensure_chunk(0, 0);
    // 非 EntityTile（stone=1）-> 不懒创建、set 拒绝（源 LevelChunk::setTileEntity LOGW return）
    level.set_tile(1, 64, 2, 1);
    assert!(level.get_tile_entity_mut(1, 64, 2).is_none());
    assert!(!level.set_tile_entity(
        1,
        64,
        2,
        StoredTileEntity::Chest(Box::new(ChestTileEntity::new()))
    ));
    assert!(level.get_tile_entity(1, 64, 2).is_none());
    // chest(54)：set_tile 的 onPlace 钩子自动创建 Chest TE（EntityTile::onPlace → setTileEntity(newTileEntity())）
    level.set_tile(1, 64, 2, 54);
    let te = level.get_tile_entity(1, 64, 2).unwrap();
    assert_eq!(te.type_id(), mc_world::tile_entity::tile_entity_type::CHEST);
    assert_eq!(te.pos(), (1, 64, 2));
    assert!(!te.is_removed());
    assert!(level
        .chunks
        .get(&(0, 0))
        .unwrap()
        .entities
        .tile_entities
        .contains_key(&(1, 64, 2)));
    // removed TE 被源入口拒绝（Level::setTileEntity: !te || te.isRemoved() -> return）
    let mut removed_chest = ChestTileEntity::new();
    removed_chest.base.removed = true;
    assert!(!level.set_tile_entity(1, 64, 2, StoredTileEntity::Chest(Box::new(removed_chest))));
    // 正常 TE -> 设置坐标/clearRemoved/替换 map 项
    assert!(level.set_tile_entity(
        1,
        64,
        2,
        StoredTileEntity::Chest(Box::new(ChestTileEntity::new()))
    ));
    let te = level.get_tile_entity(1, 64, 2).unwrap();
    assert_eq!(te.type_id(), mc_world::tile_entity::tile_entity_type::CHEST);
    assert!(!te.is_removed(), "clearRemoved");
    // onPlace 钩子：set_tile(sign) 自动创建 editable Sign TE
    level.set_tile(3, 64, 2, 63);
    assert!(matches!(
        level.get_tile_entity(3, 64, 2),
        Some(StoredTileEntity::Sign(_))
    ));
    // 移除 TE 后该处仍为 EntityTile -> get_tile_entity_mut 懒创建（LevelChunk::getTileEntity :546-565）
    assert!(level.remove_tile_entity(3, 64, 2).is_some());
    assert!(level.get_tile_entity(3, 64, 2).is_none());
    {
        let te = level.get_tile_entity_mut(3, 64, 2).unwrap();
        assert_eq!(te.type_id(), mc_world::tile_entity::tile_entity_type::SIGN);
        assert_eq!(te.pos(), (3, 64, 2));
        if let StoredTileEntity::Sign(sign) = te {
            assert!(sign.is_editable());
            sign.messages[0] = "hello".to_string();
        } else {
            panic!("expected Sign");
        }
    }
    assert!(matches!(
        level.get_tile_entity(3, 64, 2),
        Some(StoredTileEntity::Sign(_))
    ));
    // 已存在 -> get_tile_entity_mut 返回已有（不覆盖）
    if let Some(StoredTileEntity::Sign(sign)) = level.get_tile_entity_mut(3, 64, 2) {
        assert_eq!(sign.messages[0], "hello");
    } else {
        panic!("expected Sign");
    }
    // remove -> 返回被移除项并移除 map；再次获取重新懒创建（新实例）
    let removed = level.remove_tile_entity(3, 64, 2).unwrap();
    if let StoredTileEntity::Sign(sign) = removed {
        assert_eq!(sign.messages[0], "hello");
    } else {
        panic!("expected Sign");
    }
    assert!(level.get_tile_entity(3, 64, 2).is_none());
    if let Some(StoredTileEntity::Sign(sign)) = level.get_tile_entity_mut(3, 64, 2) {
        assert!(sign.messages[0].is_empty());
    } else {
        panic!("expected recreated Sign");
    }
    // y 越界 -> None / set false
    assert!(level.get_tile_entity_mut(1, -1, 2).is_none());
    assert!(!level.set_tile_entity(
        1,
        -1,
        2,
        StoredTileEntity::Sign(Box::new(SignTileEntity::new()))
    ));
}
#[test]
fn level_set_tile_entity_hooks_follow_source() {
    use mc_world::storage::entities_dat::StoredTileEntity;
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    // server 侧 set_tile(54) -> onPlace 创建 Chest TE
    assert!(level.set_tile(1, 64, 2, 54));
    assert!(matches!(
        level.get_tile_entity(1, 64, 2),
        Some(StoredTileEntity::Chest(_))
    ));
    // set_tile(0) -> old onRemove -> remove TE
    assert!(level.set_tile(1, 64, 2, 0));
    assert!(level.get_tile_entity(1, 64, 2).is_none());
    // chest -> stone：old onRemove 移除 TE
    assert!(level.set_tile(1, 64, 2, 54));
    assert!(level.set_tile(1, 64, 2, 1));
    assert!(level.get_tile_entity(1, 64, 2).is_none());
    // 同值 set_tile 返回 false、不触发钩子（保留手工 TE 状态）
    assert!(level.set_tile(2, 64, 2, 54));
    if let Some(StoredTileEntity::Chest(chest)) = level.get_tile_entity_mut(2, 64, 2) {
        chest.open_count = 7;
    } else {
        panic!("expected Chest");
    }
    assert!(!level.set_tile(2, 64, 2, 54));
    match level.get_tile_entity(2, 64, 2) {
        Some(StoredTileEntity::Chest(chest)) => {
            assert_eq!(
                chest.open_count, 7,
                "same tile returns false, no re-onPlace"
            );
        }
        _ => panic!("expected Chest"),
    }
    // client 侧 set_tile：new onPlace 不执行（源 LevelChunk::setTile :135-136 !isClientSide）
    level.is_client_side = true;
    assert!(level.set_tile(4, 64, 2, 63));
    assert!(
        level.get_tile_entity(4, 64, 2).is_none(),
        "client set_tile does not create TE"
    );
    // client 侧 set_tile：old entity tile 的 onRemove 仍执行（源 setTile 无客户端分支）
    level.is_client_side = false;
    assert!(level.set_tile(5, 64, 2, 54));
    assert!(level.get_tile_entity(5, 64, 2).is_some());
    level.is_client_side = true;
    assert!(level.set_tile(5, 64, 2, 0));
    assert!(
        level.get_tile_entity(5, 64, 2).is_none(),
        "client set_tile old onRemove"
    );
    level.is_client_side = false;
    // set_tile_and_data server：old entity -> onRemove；new entity -> onPlace
    assert!(level.set_tile_and_data(6, 64, 2, 54, 0));
    assert!(matches!(
        level.get_tile_entity(6, 64, 2),
        Some(StoredTileEntity::Chest(_))
    ));
    assert!(level.set_tile_and_data(6, 64, 2, 61, 2)); // furnace
    match level.get_tile_entity(6, 64, 2) {
        Some(StoredTileEntity::Furnace(_)) => {}
        _ => panic!("expected Furnace after set_tile_and_data replacement"),
    }
    assert!(level.set_tile_and_data(6, 64, 2, 0, 0));
    assert!(level.get_tile_entity(6, 64, 2).is_none());
    // client set_tile_and_data：new entity 不创建 TE（:95-97 !isClientSide）
    level.is_client_side = true;
    assert!(level.set_tile_and_data(7, 64, 2, 63, 0));
    assert!(
        level.get_tile_entity(7, 64, 2).is_none(),
        "client set_tile_and_data does not create TE"
    );
    level.is_client_side = false;
    // server set_tile_and_data 创建 Sign TE
    assert!(level.set_tile_and_data(8, 64, 2, 63, 0));
    assert!(matches!(
        level.get_tile_entity(8, 64, 2),
        Some(StoredTileEntity::Sign(_))
    ));
    // client set_tile_and_data：old entity tile 变更 -> removeTileEntity（:73-74），new 不创建
    level.is_client_side = true;
    assert!(level.set_tile_and_data(8, 64, 2, 54, 0));
    assert!(
        level.get_tile_entity(8, 64, 2).is_none(),
        "client set_tile_and_data removes old TE but does not create new"
    );
    level.is_client_side = false;
}

#[test]
fn level_tile_hooks_drop_container_contents_on_remove() {
    use mc_world::item_instance::ItemInstance;
    use mc_world::storage::entities_dat::StoredTileEntity;
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    // chest(54)：onPlace 建 TE，塞两件物品
    assert!(level.set_tile(1, 64, 2, 54));
    if let Some(StoredTileEntity::Chest(chest)) = level.get_tile_entity_mut(1, 64, 2) {
        chest
            .container
            .set_item(0, Some(&ItemInstance::new(264, 5, 0)));
        chest
            .container
            .set_item(1, Some(&ItemInstance::new(265, 70, 1)));
    } else {
        panic!("expected Chest");
    }
    // 移除 chest -> onRemove 掉落箱内物 + removeTileEntity
    assert!(level.set_tile(1, 64, 2, 0));
    assert!(level.get_tile_entity(1, 64, 2).is_none());
    assert!(!level.item_entities.is_empty(), "chest contents dropped");
    let sum_264: i32 = level
        .item_entities
        .iter()
        .filter(|e| e.item.id == 264)
        .map(|e| e.item.count)
        .sum();
    let sum_265: i32 = level
        .item_entities
        .iter()
        .filter(|e| e.item.id == 265)
        .map(|e| e.item.count)
        .sum();
    assert_eq!(sum_264, 5, "264 全部掉落");
    assert_eq!(sum_265, 70, "265 全部掉落");
    for e in &level.item_entities {
        assert!(
            (1.1..=1.9).contains(&e.entity.x)
                && (64.1..=64.9).contains(&e.entity.y)
                && (2.1..=2.9).contains(&e.entity.z),
            "掉落位置在方块内随机偏移: {:?}",
            (e.entity.x, e.entity.y, e.entity.z)
        );
    }
    // furnace(61)：同样掉落 3 槽物品
    level.item_entities.clear();
    assert!(level.set_tile(3, 64, 2, 61));
    if let Some(StoredTileEntity::Furnace(furnace)) = level.get_tile_entity_mut(3, 64, 2) {
        furnace.items[0] = ItemInstance::new(263, 3, 0);
        furnace.items[1] = ItemInstance::null();
        furnace.items[2] = ItemInstance::new(4, 12, 0);
    } else {
        panic!("expected Furnace");
    }
    assert!(level.set_tile(3, 64, 2, 0));
    assert!(level.get_tile_entity(3, 64, 2).is_none());
    let sum_263: i32 = level
        .item_entities
        .iter()
        .filter(|e| e.item.id == 263)
        .map(|e| e.item.count)
        .sum();
    let sum_4: i32 = level
        .item_entities
        .iter()
        .filter(|e| e.item.id == 4)
        .map(|e| e.item.count)
        .sum();
    assert_eq!((sum_263, sum_4), (3, 12));
    // 客户端：onRemove 不落物（源 !level->isClientSide 守卫）
    level.item_entities.clear();
    assert!(level.set_tile(5, 64, 2, 54));
    if let Some(StoredTileEntity::Chest(chest)) = level.get_tile_entity_mut(5, 64, 2) {
        chest
            .container
            .set_item(0, Some(&ItemInstance::new(264, 9, 0)));
    } else {
        panic!("expected Chest");
    }
    level.is_client_side = true;
    assert!(level.set_tile(5, 64, 2, 0));
    assert!(
        level.item_entities.is_empty(),
        "client removal drops nothing"
    );
    level.is_client_side = false;
    // 空箱：不产生掉落物
    level.item_entities.clear();
    assert!(level.set_tile(7, 64, 2, 54));
    assert!(level.set_tile(7, 64, 2, 0));
    assert!(level.item_entities.is_empty(), "empty chest drops nothing");
}

#[test]
fn level_tile_hooks_recalc_lock_dir_for_chest_and_furnace() {
    use mc_world::storage::entities_dat::StoredTileEntity;
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    // chest：data=2(NORTH) 且北侧实心、南侧空 -> lockDir 调整为 3(SOUTH)
    level.set_tile(1, 64, 1, 1);
    assert!(level.set_tile_and_data(1, 64, 2, 54, 2));
    assert_eq!(level.get_data(1, 64, 2), 3, "ChestTile::recalcLockDir");
    assert!(matches!(
        level.get_tile_entity(1, 64, 2),
        Some(StoredTileEntity::Chest(_))
    ));
    // chest：data=0（set_tile 路径恒清 data）-> 不进入调整分支、保持 0
    assert!(level.set_tile(3, 64, 2, 54));
    assert_eq!(level.get_data(3, 64, 2), 0);
    // chest：data=2 但北侧为空 -> 保持 2
    assert!(level.set_tile_and_data(5, 64, 2, 54, 2));
    assert_eq!(level.get_data(5, 64, 2), 2);
    // furnace：默认 3，仅东侧实心 -> 4(WEST)
    level.set_tile(8, 64, 2, 1);
    assert!(level.set_tile_and_data(7, 64, 2, 61, 0));
    assert_eq!(level.get_data(7, 64, 2), 4, "FurnaceTile::recalcLockDir");
    // furnace：仅西侧实心 -> 5(EAST)
    level.set_tile(11, 64, 2, 1);
    assert!(level.set_tile_and_data(12, 64, 2, 62, 0));
    assert_eq!(level.get_data(12, 64, 2), 5);
    // furnace：四周皆空 -> 3(SOUTH)
    assert!(level.set_tile_and_data(15, 64, 2, 61, 0));
    assert_eq!(level.get_data(15, 64, 2), 3);
    // 客户端：recalcLockDir 直接返回（源 isClientSide 守卫），data 保持传入值
    level.set_tile(9, 64, 1, 1);
    level.is_client_side = true;
    assert!(level.set_tile_and_data(9, 64, 2, 54, 2));
    assert_eq!(level.get_data(9, 64, 2), 2, "client 不重算 lockDir");
    level.is_client_side = false;
}

#[test]
fn mob_spawner_tick_schedule_and_conditions() {
    let mut level = Level::new();
    assert!(level.spawn_enemies && level.spawn_friendlies);
    assert_eq!(level.mob_spawn_tick, 0);

    // 无人时 tick_spawner 立即返回；验证每 2 tick 调度 + 计数器归零。
    level.tick_mob_spawner();
    assert_eq!(level.mob_spawn_tick, 1);
    level.tick_mob_spawner();
    assert_eq!(level.mob_spawn_tick, 0);

    // 客户端 / spawn_mobs=false → 不计数。
    level.is_client_side = true;
    level.tick_mob_spawner();
    assert_eq!(level.mob_spawn_tick, 0);
    level.is_client_side = false;
    level.spawn_mobs = false;
    level.tick_mob_spawner();
    assert_eq!(level.mob_spawn_tick, 0);
    level.spawn_mobs = true;

    // 有玩家 + spawn_enemies=false → tick_spawner 立即返回，不消耗 level.random。
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(3);
    let p = Player::new(&counter, &mut rng, false, (100, 64, 100));
    level.add_player(p);
    level.random = Random::new(7);
    level.set_spawn_settings(false, true);
    level.tick_mob_spawner();
    level.tick_mob_spawner();
    let after_disabled = level.random.next_int();
    assert_eq!(
        after_disabled,
        Random::new(7).next_int(),
        "spawn_enemies=false 时不进入刷怪循环"
    );

    // spawn_enemies=true → 进入刷怪循环（消耗随机数）。
    level.random = Random::new(7);
    level.set_spawn_settings(true, true);
    level.tick_mob_spawner();
    level.tick_mob_spawner();
    let after_enabled = level.random.next_int();
    assert_ne!(
        after_enabled,
        Random::new(7).next_int(),
        "spawn_enemies=true 时应进入刷怪循环"
    );

    // set_spawn_settings 直接改标志。
    level.set_spawn_settings(true, false);
    assert!(level.spawn_enemies && !level.spawn_friendlies);
}

#[test]
fn tick_tiles_schedules_20_samples_per_chunk_in_bounds() {
    use mc_world::level::RAND_VALUE_INIT;

    let mut level = Level::new();
    assert_eq!(level.rand_value, RAND_VALUE_INIT);
    level.tick_tiles(); // 无玩家 → _chunksToPoll 为空
    assert_eq!(level.rand_value, RAND_VALUE_INIT);

    // 玩家在 (8,64,8) → pcx=0,pcz=0；菱形偏移界内 19 区块 → 380 次采样。
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(3);
    let p = Player::new(&counter, &mut rng, false, (8, 64, 8));
    level.add_player(p);
    level.rand_value = RAND_VALUE_INIT;
    level.tick_tiles();
    let mut expected = RAND_VALUE_INIT;
    for _ in 0..380 {
        expected = expected.wrapping_mul(3).wrapping_add(1013904223);
    }
    assert_eq!(
        level.rand_value, expected,
        "(0,0) 区块 → 19 个界内区块 × 20 次采样"
    );

    // 玩家在 (16,64,16) → pcx=1,pcz=1；界内 30 区块 → 600 次采样。
    let mut level2 = Level::new();
    let counter2 = EntityIdCounter::new();
    let mut rng2 = Random::new(3);
    let p2 = Player::new(&counter2, &mut rng2, false, (16, 64, 16));
    level2.add_player(p2);
    level2.rand_value = RAND_VALUE_INIT;
    level2.tick_tiles();
    let mut expected2 = RAND_VALUE_INIT;
    for _ in 0..600 {
        expected2 = expected2.wrapping_mul(3).wrapping_add(1013904223);
    }
    assert_eq!(
        level2.rand_value, expected2,
        "(1,1) 区块 → 30 个界内区块 × 20 次采样"
    );

    // Level::tick 内调用 tick_tiles（tickPendingTicks 之后）。
    let before = level2.rand_value;
    level2.tick();
    assert_ne!(level2.rand_value, before, "Level::tick must run tickTiles");
}

#[test]
fn tick_tile_entities_runs_furnace_and_chest_and_removes_removed() {
    use mc_world::item_instance::ItemInstance;
    use mc_world::storage::entities_dat::StoredTileEntity;

    // Furnace：铁矿 + 煤 → 点燃（61 → 62），燃料消耗 1，TE 保留。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 61));
    {
        let te = level
            .get_tile_entity_mut(8, 63, 8)
            .expect("furnace TE created for 61");
        match te {
            StoredTileEntity::Furnace(f) => {
                f.items[0] = ItemInstance::new(15, 1, 0); // iron ore
                f.items[1] = ItemInstance::new(263, 1, 0); // coal
            }
            _ => panic!("expected furnace TE"),
        }
    }
    level.tick_tile_entities();
    assert_eq!(level.get_tile(8, 63, 8), 62, "furnace 61 → furnace_lit 62");
    match level.get_tile_entity(8, 63, 8).expect("furnace TE kept") {
        StoredTileEntity::Furnace(f) => {
            assert!(f.is_lit(), "lit_time > 0");
            assert!(f.items[1].is_null(), "coal consumed by 1 → null slot");
            assert_eq!(f.items[0].id, 15, "ingredient remains until burned");
        }
        _ => panic!("expected furnace TE"),
    }

    // 熄灭 + noDrop：lit_time=1、无燃料无原料 → set_lit(false) 62 → 61；内容物不掉落（furnace_no_drop）。
    {
        let te = level.get_tile_entity_mut(8, 63, 8).unwrap();
        match te {
            StoredTileEntity::Furnace(f) => {
                f.lit_time = 1;
                f.items[0] = ItemInstance::null();
                f.items[1] = ItemInstance::null();
                f.items[2] = ItemInstance::new(265, 1, 0); // iron ingot in result slot
            }
            _ => panic!("expected furnace TE"),
        }
    }
    level.tick_tile_entities();
    assert_eq!(
        level.get_tile(8, 63, 8),
        61,
        "furnace_lit → furnace when fuel gone"
    );
    match level.get_tile_entity(8, 63, 8).expect("furnace TE kept") {
        StoredTileEntity::Furnace(f) => {
            assert!(!f.is_lit());
            assert_eq!(f.items[2].id, 265, "result slot preserved (noDrop)");
        }
        _ => panic!("expected furnace TE"),
    }
    assert!(
        level.item_entities.is_empty(),
        "setLit noDrop suppresses drops"
    );

    // Chest：openCount=1（玩家开箱）→ openness 每 tick +0.1；80 tick 发一次 tileEvent(1, openCount)。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 54));
    match level.get_tile_entity_mut(2, 63, 2).expect("chest TE") {
        StoredTileEntity::Chest(c) => c.open_count = 1,
        _ => panic!("expected chest TE"),
    }
    for _ in 0..80 {
        level.tick_tile_entities();
    }
    assert_eq!(
        level.pending_tile_events,
        vec![(2, 63, 2, 1, 1)],
        "EVENT_SET_OPEN_COUNT every 4s"
    );
    match level.get_tile_entity(2, 63, 2).unwrap() {
        StoredTileEntity::Chest(c) => assert_eq!(c.openness, 1.0, "openness clamped to 1"),
        _ => panic!("expected chest TE"),
    }

    // removed TE → 从区块 map 移除，不再 tick。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(3, 63, 3, 54));
    {
        let te = level.get_tile_entity_mut(3, 63, 3).unwrap();
        te.base_mut().removed = true;
    }
    level.tick_tile_entities();
    assert!(
        level.get_tile_entity(3, 63, 3).is_none(),
        "removed TE erased from chunk"
    );
}

#[test]
fn liquid_static_water_becomes_dynamic_on_neighbor_change_and_schedules_tick() {
    let mut level = Level::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            level.ensure_chunk(cx, cz);
        }
    }
    assert!(level.set_tile(8, 63, 8, 9)); // calmWater（静态）data 0
    assert!(level.tick_next_tick_set.is_empty(), "static onPlace 不调度");
    // 邻居变化通知：(9,63,8) 处 neighborChanged → (8,63,8) 的 LiquidTileStatic::neighborChanged
    level.update_neighbors_at(9, 63, 8, 1);
    assert_eq!(level.get_tile(8, 63, 8), 8, "9 → 8 (id-1) dynamic");
    assert_eq!(level.get_data(8, 63, 8), 0, "data 保留");
    assert!(
        level.tick_next_tick_set.iter().any(|td| td.x == 8
            && td.y == 63
            && td.z == 8
            && td.tile_id == 8
            && td.delay == 5),
        "scheduled delay 5 (water)"
    );
    assert!(
        level.pending_tile_changes.is_empty(),
        "setDynamic 源不 sendTileUpdated → 不收集广播"
    );
}

#[test]
fn liquid_lava_with_water_converts_to_obsidian_or_stone_brick() {
    // data 0 + 水 → obsidian(49)
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 11)); // calmLava（静态, data 0）
    assert!(level.set_tile(9, 63, 8, 9)); // 放置静态水 → 邻居 (8,63,8) updateLiquid
    assert_eq!(
        level.get_tile(8, 63, 8),
        49,
        "lava data 0 + water → obsidian"
    );
    assert!(level.pending_tile_changes.contains(&(8, 63, 8)));

    // data 3 + 水 → stoneBrick(4)
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 10)); // dynamic lava（无水时 onPlace 不转换）
    assert!(level.set_data(8, 63, 8, 3));
    assert!(level.set_tile(9, 63, 8, 9)); // 水 → 邻居 updateLiquid
    assert_eq!(
        level.get_tile(8, 63, 8),
        4,
        "lava data 3 (<=4) + water → stoneBrick"
    );
    assert!(level.pending_tile_changes.contains(&(8, 63, 8)));

    // 水在 y+1 也触发；data 5 (>4) 不转换
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 62, 8, 10));
    assert!(level.set_data(8, 62, 8, 5));
    assert!(level.set_tile(8, 63, 8, 9)); // 上方水（触发表邻居 updateLiquid）
    assert_eq!(level.get_tile(8, 62, 8), 10, "data 5 > 4 → 不转换");
    assert!(!level.pending_tile_changes.contains(&(8, 62, 8)));
}

#[test]
fn liquid_on_place_schedules_dynamic_only() {
    // 动态水 8：onPlace → addToTickNextTick(id=8, 5)
    let mut level = Level::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            level.ensure_chunk(cx, cz);
        }
    }
    assert!(level.set_tile(8, 63, 8, 8));
    assert!(
        level.tick_next_tick_set.iter().any(|td| td.x == 8
            && td.y == 63
            && td.z == 8
            && td.tile_id == 8
            && td.delay == 5),
        "dynamic water onPlace schedules delay 5"
    );
    // 动态岩浆 10：delay 30
    let mut level = Level::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            level.ensure_chunk(cx, cz);
        }
    }
    assert!(level.set_tile(8, 63, 8, 10));
    assert!(
        level
            .tick_next_tick_set
            .iter()
            .any(|td| td.tile_id == 10 && td.delay == 30),
        "dynamic lava onPlace schedules delay 30"
    );
    // 静态水 9 / 静态岩浆 11：不调度
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 9));
    assert!(
        level.tick_next_tick_set.is_empty(),
        "static water onPlace does not schedule"
    );
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 11));
    assert!(
        level.tick_next_tick_set.is_empty(),
        "static lava onPlace does not schedule"
    );
}

#[test]
fn liquid_scheduled_tick_runs_via_pending_ticks() {
    let mut level = Level::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            level.ensure_chunk(cx, cz);
        }
    }
    assert!(level.set_tile(8, 63, 8, 9));
    level.update_neighbors_at(9, 63, 8, 1);
    assert_eq!(level.get_tile(8, 63, 8), 8, "setDynamic");
    level.time = 4; // 下一次 Level::tick 后 time=5 → delay 5 到期
    level.tick();
    // 动态水 tick → setStatic(9) + 下流 (8,62,8) 8/data 8；源 setTileAndData 的邻居通知会再次
    // re-dynamicize 上方静态水（LiquidTileStatic::neighborChanged），故 (8,63,8) 终态为 8。
    assert_eq!(
        level.get_tile(8, 63, 8),
        8,
        "re-dynamicized after below set"
    );
    assert_eq!(level.get_tile(8, 62, 8), 8, "flowing water below");
    assert_eq!(level.get_data(8, 62, 8), 8, "depth 0 + 8");
    assert!(level.tick_tile_changes.contains(&(8, 62, 8)));
    assert!(level.tick_tile_changes.contains(&(8, 63, 8)));
}

#[test]
fn client_multiplayer_level_reset_mechanism_matches_source() {
    use mc_world::level::CLIENT_RESET_TICKS;

    // 1) setTileNoUpdate：记录旧 tile/data；第 80 tick 回滚（源 MultiPlayerLevel::tick :68-76）。
    let mut level = Level::new();
    level.multiplayer_client = true;
    level.ensure_chunk(0, 0);
    assert!(level.client_set_tile_no_update(1, 10, 2, 7));
    assert_eq!(level.get_tile(1, 10, 2), 7);
    assert_eq!(level.client_update_resets.len(), 1);
    let r = level.client_update_resets[0];
    assert_eq!(
        (r.x, r.y, r.z, r.ticks, r.tile, r.data),
        (1, 10, 2, CLIENT_RESET_TICKS, 0, 0)
    );
    for _ in 0..CLIENT_RESET_TICKS - 1 {
        level.tick();
    }
    assert_eq!(level.get_tile(1, 10, 2), 7, "第 79 tick 尚未回滚");
    assert_eq!(level.client_update_resets.len(), 1);
    level.tick();
    assert_eq!(level.get_tile(1, 10, 2), 0, "第 80 tick 回滚旧 tile");
    assert!(level.client_update_resets.is_empty());

    // 2) setDataNoUpdate：记录旧 tile/data，回滚恢复旧值。
    let mut level = Level::new();
    level.multiplayer_client = true;
    level.ensure_chunk(0, 0);
    level.set_tile_and_data(2, 5, 2, 3, 1);
    assert!(level.client_set_data_no_update(2, 5, 2, 9));
    assert_eq!(level.get_data(2, 5, 2), 9);
    assert_eq!(
        (
            level.client_update_resets[0].tile,
            level.client_update_resets[0].data
        ),
        (3, 1)
    );
    for _ in 0..CLIENT_RESET_TICKS {
        level.tick();
    }
    assert_eq!((level.get_tile(2, 5, 2), level.get_data(2, 5, 2)), (3, 1));

    // 3) setTileAndDataNoUpdate：记录旧 tile/data。
    assert!(level.client_set_tile_and_data_no_update(2, 5, 2, 4, 3));
    assert_eq!((level.get_tile(2, 5, 2), level.get_data(2, 5, 2)), (4, 3));
    assert_eq!(
        (
            level.client_update_resets[0].tile,
            level.client_update_resets[0].data
        ),
        (3, 1)
    );

    // 4) doSetTileAndData：clearResetRegion(同格) 后写入，不产生新回滚项。
    let mut level = Level::new();
    level.multiplayer_client = true;
    level.ensure_chunk(0, 0);
    level.set_tile(4, 6, 1, 3);
    assert!(level.client_set_tile_no_update(4, 6, 1, 6));
    assert_eq!(level.client_update_resets.len(), 1);
    assert!(level.client_do_set_tile_and_data(4, 6, 1, 5, 1));
    assert!(level.client_update_resets.is_empty(), "同格回滚项被清除");
    assert_eq!((level.get_tile(4, 6, 1), level.get_data(4, 6, 1)), (5, 1));

    // 5) clearResetRegion：只移除盒内项。
    assert!(level.client_set_tile_no_update(1, 10, 2, 7));
    assert!(level.client_set_tile_no_update(3, 10, 2, 7));
    assert_eq!(level.client_update_resets.len(), 2);
    level.clear_reset_region(1, 10, 2, 1, 10, 2);
    assert_eq!(level.client_update_resets.len(), 1);
    assert_eq!(level.client_update_resets[0].x, 3);
}
