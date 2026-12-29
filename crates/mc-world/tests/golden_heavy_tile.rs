//! 重力方块/计划刻测试（PORT-NET-093）：TickNextTickData / Level::addToTickNextTick & tickPendingTicks /
//! HeavyTile（sand 12 / gravel 13）onPlace/neighborChanged/tick/checkSlide / FallingTile 实体。
//!
//! 对拍基准：TickNextTickData.{h,cpp}、Level.cpp:338-358,706-719,1307-1330、HeavyTile.{h,cpp}、FallingTile.{h,cpp}。

use mc_core::random::Random;
use mc_world::entity::falling_tile::{FallingTile, FALLING_TILE_ENTITY_TYPE};
use mc_world::entity::mob::NoMobLevel;
use mc_world::entity::EntityIdCounter;
use mc_world::level::Level;
use mc_world::tick_next_tick::TickNextTickData;

fn flat_world() -> Level {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    for x in 0..16 {
        for z in 0..16 {
            level.set_tile(x, 63, z, 1);
        }
    }
    level
}

fn add_chunks(level: &mut Level, from: i32, to: i32) {
    for cx in from..=to {
        for cz in from..=to {
            level.ensure_chunk(cx, cz);
        }
    }
}

#[test]
fn tick_next_tick_data_ordering_and_hash_code() {
    let (x, y, z, tile_id) = (1i32, 2i32, 3i32, 12i32);
    let a = TickNextTickData::new(x, y, z, tile_id);
    assert_eq!(a.x, x);
    assert_eq!(a.y, y);
    assert_eq!(a.z, z);
    assert_eq!(a.tile_id, tile_id);
    assert_eq!(a.delay, 0);
    assert_eq!(
        a.hash_code(),
        (((x * 128 * 1024) + (z * 128) + y) * 256) + tile_id
    );
    let b = TickNextTickData::new(x, y, z, tile_id);
    assert!(a.same_block(&b), "operator== 比 x,y,z,tileId");
    assert!(a < b, "同 delay 按 c 升序（先建 < 后建）");
    // delay 优先于 c
    let mut early_c_late = a.clone();
    early_c_late.set_delay(10);
    let mut late_c_early = b.clone();
    late_c_early.set_delay(5);
    assert!(late_c_early < early_c_late);
    // 同 delay 按 c
    let mut same_a = a.clone();
    same_a.set_delay(5);
    assert!(same_a < late_c_early);
}

#[test]
fn heavy_tile_on_place_schedules_with_delay_two() {
    let mut level = flat_world();
    add_chunks(&mut level, -1, 1);
    level.time = 10;
    level.set_tile(4, 64, 4, 12);
    assert_eq!(level.tick_next_tick_set.len(), 1, "onPlace schedules tick");
    let td = level.tick_next_tick_set.iter().next().unwrap();
    assert_eq!((td.x, td.y, td.z, td.tile_id), (4, 64, 4, 12));
    assert_eq!(td.delay, 12, "delay = tickDelay(2) + time(10)");
    // delay 未到（time=10 < 12）→ tickPendingTicks(false) break，不执行也不移除
    level.tick_pending_ticks(false);
    assert_eq!(level.tick_next_tick_set.len(), 1);
    // time=12 → 执行并擦除（下方有石头 → checkSlide 不下落）
    level.time = 12;
    level.tick_pending_ticks(false);
    assert!(level.tick_next_tick_set.is_empty(), "executed & erased");
    assert_eq!(level.get_tile(4, 64, 4), 12, "supported by stone");
}

#[test]
fn heavy_tile_falls_instantly_when_chunk_radius_missing() {
    let mut level = flat_world();
    // 3x3 chunks：满足调度/执行所需 r=8，但不满足 checkSlide 的 r=32 → insta-fall 分支
    add_chunks(&mut level, -1, 1);
    level.time = 0;
    level.set_tile(4, 70, 4, 12);
    assert_eq!(level.tick_next_tick_set.len(), 1);
    level.time = 2;
    level.tick_pending_ticks(false);
    assert_eq!(level.get_tile(4, 70, 4), 0, "original tile removed");
    assert_eq!(level.get_tile(4, 64, 4), 12, "dropped to stone support");
    assert!(
        level.falling_tiles.is_empty(),
        "insta-fall creates no entity"
    );
}

#[test]
fn heavy_tile_creates_falling_tile_then_lands_and_replaces_block() {
    let mut level = flat_world();
    // 5x5 chunks：hasChunksAt(r=32) true → entity 分支
    add_chunks(&mut level, -2, 2);
    level.time = 0;
    level.set_tile(8, 70, 8, 12);
    assert_eq!(level.tick_next_tick_set.len(), 1);
    level.time = 2;
    level.tick_pending_ticks(false);
    assert_eq!(level.falling_tiles.len(), 1, "FallingTile spawned");
    let ft = &level.falling_tiles[0];
    assert_eq!((ft.entity.x, ft.entity.y, ft.entity.z), (8.5, 70.5, 8.5));
    assert_eq!((ft.tile, ft.data, ft.time), (12, 0, 0));
    assert_eq!(
        level.get_tile(8, 70, 8),
        12,
        "block stays until entity time==1"
    );
    // 实体 tick：time==1 时清原方块，随后下落到 y=64 落地放回
    let mut rng = Random::new(0);
    let mut ml = NoMobLevel;
    for _ in 0..200 {
        level.tick_entities(&mut rng, &mut ml);
        if level.falling_tiles.is_empty() {
            break;
        }
    }
    assert!(level.falling_tiles.is_empty(), "landed & removed");
    assert_eq!(level.get_tile(8, 70, 8), 0, "original removed at time==1");
    assert_eq!(level.get_tile(8, 64, 8), 12, "landed on floor");
}

#[test]
fn heavy_tile_neighbor_changed_schedules_when_support_removed() {
    let mut level = flat_world();
    add_chunks(&mut level, -1, 1);
    level.time = 0;
    level.set_tile(4, 64, 4, 12);
    // 先让 onPlace 的调度失效（清空集合），验证仅由邻居变化触发
    level.tick_next_tick_set.clear();
    level.set_tile(4, 63, 4, 0);
    assert_eq!(
        level.tick_next_tick_set.len(),
        1,
        "neighborChanged schedules"
    );
    let td = level.tick_next_tick_set.iter().next().unwrap();
    assert_eq!((td.x, td.y, td.z, td.tile_id), (4, 64, 4, 12));
    level.time = 2;
    level.tick_pending_ticks(false);
    // 无支撑且 r=32 区块不全 → 直接落到底（y=0 处无支撑则移除）
    assert_eq!(level.get_tile(4, 64, 4), 0);
}

#[test]
fn falling_tile_nbt_roundtrip_and_defaults() {
    let counter = EntityIdCounter::new();
    let mut ft = FallingTile::new_at(&counter, 1.0, 2.0, 3.0, 12, 3);
    assert_eq!(ft.entity.entity_type, FALLING_TILE_ENTITY_TYPE);
    assert_eq!(ft.entity.entity_type, 66);
    assert_eq!((ft.tile, ft.data, ft.time), (12, 3, 0));
    assert_eq!((ft.entity.x, ft.entity.y, ft.entity.z), (1.0, 2.0, 3.0));
    assert_eq!((ft.entity.bb_width, ft.entity.bb_height), (0.98, 0.98));
    assert!(ft.entity.blocks_building);
    assert!(!ft.entity.make_step_sound);
    assert_eq!((ft.entity.xd, ft.entity.yd, ft.entity.zd), (0.0, 0.0, 0.0));
    assert!(ft.is_pickable());
    ft.time = 7;
    let mut tag = std::collections::BTreeMap::new();
    ft.add_additional_save_data(&mut tag);
    assert_eq!(tag.get("Tile"), Some(&mc_core::nbt::Tag::Byte(12)));
    assert_eq!(tag.get("Data"), Some(&mc_core::nbt::Tag::Byte(3)));
    assert_eq!(tag.get("Time"), Some(&mc_core::nbt::Tag::Byte(7)));
    let mut loaded = FallingTile::new_default(&counter);
    loaded.read_additional_save_data(&tag);
    assert_eq!((loaded.tile, loaded.data, loaded.time), (12, 3, 7));
    let d = FallingTile::new_default(&counter);
    assert_eq!((d.tile, d.data, d.time), (0, 0, 0));
}

#[test]
fn falling_tile_removes_itself_when_tile_is_air() {
    let mut level = flat_world();
    let counter = EntityIdCounter::new();
    let mut ft = FallingTile::new_at(&counter, 8.5, 70.5, 8.5, 12, 0);
    ft.tick(&mut level);
    assert!(ft.entity.removed, "tile==0 guard removes entity");
}

#[test]
fn falling_tile_timeout_removes_after_100_ticks_in_air() {
    // 无地面（空世界）→ 不会落地，验证 time > 100 超时移除分支
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    level.set_tile(8, 120, 8, 12);
    let counter = EntityIdCounter::new();
    let mut ft = FallingTile::new_at(&counter, 8.5, 120.5, 8.5, 12, 0);
    for i in 1..=100 {
        ft.tick(&mut level);
        assert!(!ft.entity.removed, "time={i} <= 100 should stay");
    }
    ft.tick(&mut level);
    assert!(ft.entity.removed, "time>100 && !onGround → remove");
}

#[test]
fn level_may_place_handles_water_fire_and_replaceable() {
    let mut level = flat_world();
    // 空位 → true
    assert!(level.may_place(12, 4, 70, 4, true, 1));
    // 水/岩浆/火/topSnow 视作 NULL → true
    level.set_tile(4, 70, 4, 8);
    assert!(level.may_place(12, 4, 70, 4, true, 1));
    level.set_tile(4, 70, 4, 51);
    assert!(level.may_place(12, 4, 70, 4, true, 1));
    // 石头（不可替换）→ false
    level.set_tile(4, 70, 4, 1);
    assert!(!level.may_place(12, 4, 70, 4, true, 1));
    // ignoreEntities=false：箱子实体（blocksBuilding）挡住 → false
    let mut level2 = flat_world();
    let counter = EntityIdCounter::new();
    let ft = FallingTile::new_at(&counter, 4.5, 64.0, 4.5, 12, 0);
    level2.add_falling_tile(ft);
    assert!(!level2.may_place(12, 4, 64, 4, false, 1));
}
