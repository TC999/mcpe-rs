//! Explosion 对拍测试（PORT-NET-087）。
//!
//! 对拍基准：Explosion.cpp:116-164（finalizeExplosion）、TilePos.h:24-41（std::set 以 hashCode 排序）。

use mc_core::random::Random;
use mc_world::entity::mob::kinds::spawn_zombie;
use mc_world::entity::mob::player::Player;
use mc_world::entity::mob::NoMobLevel;
use mc_world::entity::EntityIdCounter;
use mc_world::explosion::{Explosion, ExplosionSource};
use mc_world::item_instance::ItemInstance;
use mc_world::level::{get_seen_percent, Level};
use mc_world::phys::AABB;
use mc_world::pos::Pos;
use mc_world::storage::entities_dat::StoredTileEntity;
use mc_world::tile_table::is_solid;

#[test]
fn to_blow_uses_tile_pos_hash_code_set_semantics() {
    let mut e = Explosion::new(0.0, 0.0, 0.0, 4.0);
    e.insert_to_blow(1, 2, 3);
    e.insert_to_blow(1, 2, 3);
    assert_eq!(e.to_blow.len(), 1, "同坐标去重");
    // hashCode 冲突：(256,0,0) 与 (0,0,1) 同为 256 -> std::set 视为同一元素，保留首次插入
    assert_eq!(
        Pos::create_hash_code(256, 0, 0),
        Pos::create_hash_code(0, 0, 1)
    );
    e.insert_to_blow(256, 0, 0);
    e.insert_to_blow(0, 0, 1);
    assert_eq!(e.to_blow.len(), 2, "hashCode 冲突不新增元素");
    assert_eq!(e.to_blow.get(&256), Some(&Pos::new(256, 0, 0)));
    // 迭代顺序 = hashCode 升序
    let order: Vec<i32> = e.to_blow.keys().copied().collect();
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(order, sorted);
}

#[test]
fn finalize_explosion_on_client_removes_tiles_without_drops() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    level.is_client_side = true;
    assert!(level.set_tile(1, 64, 2, 1)); // stone
    assert!(level.set_tile(2, 64, 2, 1));
    let mut e = Explosion::new(1.5, 64.5, 2.5, 4.0);
    e.insert_to_blow(1, 64, 2);
    e.insert_to_blow(2, 64, 2);
    e.finalize_explosion(&mut level, &mut Random::new(0));
    assert_eq!(level.get_tile(1, 64, 2), 0);
    assert_eq!(level.get_tile(2, 64, 2), 0);
    assert!(level.item_entities.is_empty(), "客户端不落物");
    // 粒子随机消耗：j%8==0 的块组各 5 次 nextFloat（xa/ya/za + speed 两次）；两块 -> 仅 j=0 一组
    let mut expected = Random::new(0);
    for _ in 0..5 {
        expected.next_float();
    }
    assert_eq!(level.random.next_float(), expected.next_float());
}

#[test]
fn finalize_explosion_on_server_drops_and_removes_containers() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    // chest 与其中的物品：set_tile 的 onPlace 钩子建 TE
    assert!(level.set_tile(1, 64, 2, 54));
    if let Some(StoredTileEntity::Chest(chest)) = level.get_tile_entity_mut(1, 64, 2) {
        chest
            .container
            .set_item(0, Some(&ItemInstance::new(264, 5, 0)));
    } else {
        panic!("expected Chest");
    }
    let mut e = Explosion::new(1.5, 64.5, 2.5, 4.0);
    e.insert_to_blow(1, 64, 2);
    e.finalize_explosion(&mut level, &mut Random::new(0));
    assert_eq!(level.get_tile(1, 64, 2), 0);
    assert!(level.get_tile_entity(1, 64, 2).is_none(), "TE 随方块移除");
    let sum_264: i32 = level
        .item_entities
        .iter()
        .filter(|it| it.item.id == 264)
        .map(|it| it.item.count)
        .sum();
    assert_eq!(sum_264, 5, "服务端掉落箱内物");
}

#[test]
fn finalize_explosion_ignores_empty_tiles() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let mut e = Explosion::new(0.0, 64.0, 0.0, 2.0);
    e.insert_to_blow(3, 70, 3); // 空气
    e.finalize_explosion(&mut level, &mut Random::new(0));
    assert_eq!(level.get_tile(3, 70, 3), 0);
    assert!(level.item_entities.is_empty());
}

/// 源 `Explosion::explode`（Explosion.cpp:19-114）：16³ 壳层射线（无内部点）对实心石块收集 `toBlow`，
/// `finalize_explosion` 再清除；远处石块不受影响。
#[test]
fn explode_ray_shell_collects_and_finalize_clears_blocks() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    for x in 0..16 {
        for z in 0..16 {
            level.set_tile(x, 64, z, 1); // stone 层
        }
    }
    let mut explosion = Explosion::new(8.0, 64.0, 8.0, 4.0);
    let mut ml = NoMobLevel;
    explosion.explode(&mut level, &mut ml, &mut Random::new(0));
    assert!(!explosion.to_blow.is_empty());
    assert!(
        explosion.to_blow.values().any(|p| *p == Pos::new(8, 64, 8)),
        "所有射线首格都在爆心所在方块"
    );
    assert!(
        !explosion
            .to_blow
            .values()
            .any(|p| *p == Pos::new(15, 64, 15)),
        "远处方块不入 toBlow"
    );
    for p in explosion.to_blow.values() {
        // 射线最远 = r*1.3/0.225*0.3 ≈ 1.733r < 2r，取 2r 上界
        assert!((p.x - 8).abs() <= 8 && (p.y - 64).abs() <= 8 && (p.z - 8).abs() <= 8);
    }
    explosion.finalize_explosion(&mut level, &mut Random::new(0));
    assert_eq!(level.get_tile(8, 64, 8), 0, "命中方块被清除");
    assert_eq!(level.get_tile(15, 64, 15), 1, "远处方块保留");
}

/// 壳层点 = 16³ - 14³ = 1352：每个方向消耗 1 次 `level.random.nextFloat`。
#[test]
fn explode_ray_consumes_level_random_per_shell_direction() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    level.random = Random::new(7);
    let mut explosion = Explosion::new(0.5, 64.0, 0.5, 2.0);
    let mut ml = NoMobLevel;
    explosion.explode(&mut level, &mut ml, &mut Random::new(0));
    let mut expected = Random::new(7);
    for _ in 0..(16i32.pow(3) - 14i32.pow(3)) {
        expected.next_float();
    }
    assert_eq!(level.random.next_float(), expected.next_float());
}

/// 实体冲击：玩家/生物/掉落物在 `2r` 内按 `getSeenPercent` 折算伤害并叠加击退。
#[test]
fn explode_damages_and_pushes_entities_within_double_radius() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let counter = EntityIdCounter::new();
    let mut spawn_rng = Random::new(1);
    let mut zombie = spawn_zombie(&counter, &mut spawn_rng);
    zombie.entity.set_pos(3.5, 64.0, 0.5);
    level.add_mob(zombie);
    let mut player = Player::new(&counter, &mut spawn_rng, false, (0, 64, 0));
    player.mob.entity.set_pos(0.5, 64.0, 2.5);
    level.add_player(player);
    let item_idx = level.spawn_item(0.5, 64.0, -2.5, 264, 1, 0, &mut spawn_rng);
    level.item_entities[item_idx].health = 5;
    let mut explosion = Explosion::new(0.5, 64.0, 0.5, 2.0);
    let mut ml = NoMobLevel;
    explosion.explode(&mut level, &mut ml, &mut Random::new(0));
    // zombie: dist = 3/4 = 0.75 -> push = 0.25; dmg = (0.25*0.25+0.25)/2*8*4+1 = 5+1 = 6
    assert_eq!(level.mobs[0].health, 12 - 6);
    assert!((level.mobs[0].entity.xd - 0.25).abs() < 1e-3);
    // player: dist = 2/4 = 0.5 -> push = 0.5; dmg = (0.25+0.5)/2*8*4+1 = 12+1 = 13
    assert_eq!(level.entities[0].mob.health, 20 - 13);
    assert!((level.entities[0].mob.entity.zd - 0.5).abs() < 1e-3);
    // item: dist = 3/4 = 0.75 -> dmg 6 >= health 5 -> removed
    assert!(level.item_entities[0].entity.removed);
}

#[test]
fn explode_skips_source_entity() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let counter = EntityIdCounter::new();
    let mut spawn_rng = Random::new(1);
    let mut zombie = spawn_zombie(&counter, &mut spawn_rng);
    zombie.entity.set_pos(3.5, 64.0, 0.5);
    let zid = zombie.entity.entity_id;
    level.add_mob(zombie);
    let mut explosion = Explosion::new(0.5, 64.0, 0.5, 2.0);
    explosion.source = Some(ExplosionSource {
        x: 0.5,
        z: 0.5,
        entity_id: zid,
        hostile: false,
    });
    let mut ml = NoMobLevel;
    explosion.explode(&mut level, &mut ml, &mut Random::new(0));
    assert_eq!(level.mobs[0].health, 12, "source 自身不受爆炸伤害");
}

/// fire 分支：逆序遍历 `toBlow`（hashCode 降序），`t == 0 && solid[below] && nextInt(3) == 0` 铺火。
#[test]
fn explode_fire_places_fire_only_on_air_above_solid_in_reverse_order() {
    let build = || {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        for x in 0..12 {
            for z in 0..12 {
                level.set_tile(x, 63, z, 1);
            }
        }
        level
    };
    let mut probe_level = build();
    let mut probe = Explosion::new(6.0, 64.5, 6.0, 2.0);
    probe.explode(&mut probe_level, &mut NoMobLevel, &mut Random::new(0));

    let mut expected: Vec<(i32, i32, i32)> = Vec::new();
    let mut rng = Random::new(5);
    for tp in probe.to_blow.values().rev() {
        let t = probe_level.get_tile(tp.x, tp.y, tp.z);
        let below = probe_level.get_tile(tp.x, tp.y - 1, tp.z);
        if t == 0
            && (0..=255).contains(&below)
            && is_solid(below as u8)
            && rng.next_int_bounded(3) == 0
        {
            expected.push((tp.x, tp.y, tp.z));
        }
    }
    expected.sort_unstable();

    let mut level = build();
    let mut explosion = Explosion::new(6.0, 64.5, 6.0, 2.0);
    explosion.fire = true;
    explosion.random = Random::new(5);
    explosion.explode(&mut level, &mut NoMobLevel, &mut Random::new(0));
    let mut actual: Vec<(i32, i32, i32)> = Vec::new();
    for x in 0..12 {
        for y in 60..70 {
            for z in 0..12 {
                if level.get_tile(x, y, z) == 51 {
                    actual.push((x, y, z));
                }
            }
        }
    }
    actual.sort_unstable();
    assert_eq!(actual, expected);
}

/// `getSeenPercent`（Level.cpp:1674-1691）：空场地 1.0，石墙完全遮挡 → 0.0。
#[test]
fn get_seen_percent_one_when_clear_and_zero_behind_wall() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let bb = AABB::new(2.0, 64.0, 0.2, 2.6, 65.8, 0.8);
    let center = (0.5, 64.5, 0.5);
    assert_eq!(get_seen_percent(&level, center, &bb), 1.0);
    for y in 62..=67 {
        level.set_tile(1, y, 0, 1);
    }
    assert_eq!(get_seen_percent(&level, center, &bb), 0.0);
}

/// 源 `Level::explode(Entity*, x, y, z, r, fire)`（Level.cpp:1658-1672）世界侧包装：
/// 服务端返回 `Some(to_blow)` 并 finalize；客户端返回 `None` 且不改世界。
#[test]
fn level_explode_returns_to_blow_on_server_and_none_on_client() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    for x in 0..16 {
        for z in 0..16 {
            level.set_tile(x, 64, z, 1);
        }
    }
    let mut ml = NoMobLevel;
    let to_blow = level
        .explode(
            None,
            8.0,
            64.0,
            8.0,
            4.0,
            false,
            &mut ml,
            &mut Random::new(0),
        )
        .expect("server-side returns toBlow");
    assert!(!to_blow.is_empty());
    assert_eq!(level.get_tile(8, 64, 8), 0, "finalize 清除命中方块");
    // 客户端侧守卫：不返回 toBlow、不改方块
    let mut client = Level::new();
    client.ensure_chunk(0, 0);
    client.is_client_side = true;
    client.set_tile(1, 64, 1, 1);
    let got = client.explode(
        None,
        1.0,
        64.0,
        1.0,
        2.0,
        false,
        &mut ml,
        &mut Random::new(0),
    );
    assert!(got.is_none());
    assert_eq!(client.get_tile(1, 64, 1), 1);
}
