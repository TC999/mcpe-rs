//! PORT-NET-141：`Level::tickEntities` 单表插入序（`entity_order` 驱动）。

use mc_core::random::Random;
use mc_world::entity::mob::player::Player;
use mc_world::entity::mob::NoMobLevel;
use mc_world::entity::EntityIdCounter;
use mc_world::level::Level;

fn has_item_264(level: &Level) -> bool {
    level.entities[0]
        .inventory
        .base
        .items
        .iter()
        .flatten()
        .any(|i| i.id == 264)
}

/// item 先加入、player 后加入（源单表顺序 = item 在 player 之前）：
/// item 先 tick（`throw_time` 1→0），随后 player tick 内 `Player::tick` 的 `playerTouch` 同 tick 拾取。
fn level_with(item_first: bool) -> (Level, Random) {
    let mut level = Level::new();
    let mut random = Random::new(7);
    let counter = EntityIdCounter::new();
    let player = Player::new(&counter, &mut random, false, (0, 64, 0));
    let add_item = |level: &mut Level, random: &mut Random| {
        let idx = level.spawn_item(0.5, 64.5, 0.5, 264, 1, 0, random);
        level.item_entities[idx].throw_time = 1;
    };
    if item_first {
        add_item(&mut level, &mut random);
        level.add_player(player);
    } else {
        level.add_player(player);
        add_item(&mut level, &mut random);
    }
    (level, random)
}

#[test]
fn item_before_player_is_picked_up_in_same_tick() {
    let (mut level, mut random) = level_with(true);
    // 源单表插入序：item 在 player 之前 → item.tick 先让 throw_time 1→0，Player::tick 随后拾取
    level.tick_entities(&mut random, &mut NoMobLevel);
    assert!(has_item_264(&level), "item tick 后 player 同 tick 拾取");
    assert!(
        level.item_entities[0].entity.removed,
        "被拾取的 item 标记 removed"
    );
    // 下一 tick 清理 removed 实体（源 `entities.erase` + `entityRemoved`）
    level.tick_entities(&mut random, &mut NoMobLevel);
    assert!(level.item_entities.is_empty(), "removed 实体下一 tick 清理");
    assert_eq!(
        level.entity_order.len(),
        1,
        "顺序表同步移除 item（仅剩 player）"
    );
    assert_eq!(level.entity_order[0].0, mc_world::level::EntityKind::Player);
}

#[test]
fn player_before_item_does_not_pick_up_until_next_tick() {
    let (mut level, mut random) = level_with(false);
    // 源单表插入序：player 在 item 之前 → player 拾取时 item.throw_time 仍为 1（不拾取）；随后 item tick 1→0
    level.tick_entities(&mut random, &mut NoMobLevel);
    assert!(
        !has_item_264(&level),
        "player 先 tick 时 throw_time!=0 不拾取"
    );
    assert_eq!(level.item_entities[0].throw_time, 0);
    assert!(!level.item_entities[0].entity.removed);
    // 下一 tick：item 已 throw_time=0，player 先 tick → 拾取
    level.tick_entities(&mut random, &mut NoMobLevel);
    assert!(has_item_264(&level), "下一 tick 拾取");
    let _ = level.tick_entities(&mut random, &mut NoMobLevel);
    assert!(level.item_entities.is_empty(), "再下一 tick 清理");
}
