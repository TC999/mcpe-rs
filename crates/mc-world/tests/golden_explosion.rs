//! Explosion 对拍测试（PORT-NET-087）。
//!
//! 对拍基准：Explosion.cpp:116-164（finalizeExplosion）、TilePos.h:24-41（std::set 以 hashCode 排序）。

use mc_core::random::Random;
use mc_world::explosion::Explosion;
use mc_world::item_instance::ItemInstance;
use mc_world::level::Level;
use mc_world::pos::Pos;
use mc_world::storage::entities_dat::StoredTileEntity;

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
    e.finalize_explosion(&mut level);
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
    e.finalize_explosion(&mut level);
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
    e.finalize_explosion(&mut level);
    assert_eq!(level.get_tile(3, 70, 3), 0);
    assert!(level.item_entities.is_empty());
}
