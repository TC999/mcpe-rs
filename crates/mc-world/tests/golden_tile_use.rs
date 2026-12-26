//! `Tile::use` 子集测试（PORT-NET-101）：活板门（TrapDoorTile::use/setOpen）与栅栏门（FenceGateTile::use）。
//! 对拍基准：`TrapDoorTile.cpp:65-84`、`FenceGateTile.h:70-95`。

use mc_world::level::Level;
use mc_world::tile_use::*;

fn lvl() -> Level {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    level
}

#[test]
fn trapdoor_use_toggles_open_bit_and_keeps_dir() {
    let mut level = lvl();
    level.set_tile_and_data(4, 64, 4, TRAPDOOR_ID as i32, 2);
    let (handled, changed, sound) = trapdoor_use(&mut level, 4, 64, 4);
    assert!(handled && sound);
    assert_eq!(changed, Some((4, 64, 4)));
    assert_eq!(level.get_data(4, 64, 4), 6, "dir2 | open4");
    let (handled, changed, sound) = trapdoor_use(&mut level, 4, 64, 4);
    assert!(handled && sound);
    assert_eq!(changed, Some((4, 64, 4)));
    assert_eq!(level.get_data(4, 64, 4), 2, "dir2 保留");
    level.set_tile_and_data(5, 64, 4, 1, 0);
    assert_eq!(trapdoor_use(&mut level, 5, 64, 4), (false, None, false));
}

#[test]
fn trapdoor_set_open_guards_state() {
    let mut level = lvl();
    level.set_tile_and_data(4, 64, 4, TRAPDOOR_ID as i32, 0);
    assert_eq!(
        trapdoor_set_open(&mut level, 4, 64, 4, false),
        (None, false)
    );
    assert_eq!(
        trapdoor_set_open(&mut level, 4, 64, 4, true),
        (Some((4, 64, 4)), true)
    );
    assert_eq!(level.get_data(4, 64, 4), 4);
    assert_eq!(trapdoor_set_open(&mut level, 4, 64, 4, true), (None, false));
    assert_eq!(
        trapdoor_set_open(&mut level, 4, 64, 4, false),
        (Some((4, 64, 4)), true)
    );
    assert_eq!(level.get_data(4, 64, 4), 0);
}

#[test]
fn fence_gate_use_opens_with_player_facing_and_closes() {
    let mut level = lvl();
    level.set_tile_and_data(5, 64, 5, FENCE_GATE_ID as i32, 0);
    // yRot 180 → dir=2；原方向 0 == (2+2)%4 → 新方向 2；data = 2|4 = 6
    let (handled, changed, sound) = fence_gate_use(&mut level, 5, 64, 5, 180.0);
    assert!(handled && sound);
    assert_eq!(changed, Some((5, 64, 5)));
    assert_eq!(level.get_data(5, 64, 5), 6);
    // 打开态再次使用 → 关闭（保留方向位）
    let (handled, changed, sound) = fence_gate_use(&mut level, 5, 64, 5, 0.0);
    assert!(handled && sound);
    assert_eq!(changed, Some((5, 64, 5)));
    assert_eq!(level.get_data(5, 64, 5), 2);
    // yRot 0 → dir=0；current 2 == (0+2)%4 → data=0|4=4
    let (handled, changed, sound) = fence_gate_use(&mut level, 5, 64, 5, 0.0);
    assert!(handled && sound);
    assert_eq!(changed, Some((5, 64, 5)));
    assert_eq!(level.get_data(5, 64, 5), 4);
    // 不同朝向不翻转方向（current != (dir+2)%4）：dir=1，current=0 → data=0|4=4
    let (handled, changed, sound) = fence_gate_use(&mut level, 5, 64, 5, 90.0);
    assert!(handled && sound);
    assert_eq!(changed, Some((5, 64, 5)));
    assert_eq!(level.get_data(5, 64, 5), 0, "关闭后保留原方向 0");
    let (handled, changed, sound) = fence_gate_use(&mut level, 5, 64, 5, 90.0);
    assert!(handled && sound);
    assert_eq!(changed, Some((5, 64, 5)));
    assert_eq!(
        level.get_data(5, 64, 5),
        4,
        "current0 != (1+2)%4=3 → 方向不变"
    );
    level.set_tile_and_data(6, 64, 5, 1, 0);
    assert_eq!(
        fence_gate_use(&mut level, 6, 64, 5, 0.0),
        (false, None, false)
    );
}

#[test]
fn use_tile_dispatches_only_trapdoor_and_fence_gate() {
    let mut level = lvl();
    level.set_tile_and_data(4, 64, 4, TRAPDOOR_ID as i32, 0);
    assert!(use_tile(&mut level, 4, 64, 4, 0.0).0);
    assert_eq!(level.get_data(4, 64, 4), 4);
    level.set_tile_and_data(5, 64, 4, FENCE_GATE_ID as i32, 0);
    assert!(use_tile(&mut level, 5, 64, 4, 0.0).0);
    assert_eq!(level.get_data(5, 64, 4), 4);
    level.set_tile_and_data(6, 64, 4, 64, 0);
    assert_eq!(use_tile(&mut level, 6, 64, 4, 0.0), (false, None, false));
}

/// PORT-NET-102：`RedStoneOreTile::interact`/`use`（RedStoneOreTile.h:40-67）。
#[test]
fn redstone_ore_interact_lights_and_use_returns_false() {
    let mut level = lvl();
    level.set_tile_and_data(4, 64, 4, REDSTONE_ORE_ID as i32, 0);
    assert!(redstone_ore_interact(&mut level, 4, 64, 4));
    assert_eq!(level.get_tile(4, 64, 4), REDSTONE_ORE_LIT_ID as i32);
    // 已点亮 → interact 不改方块
    assert!(!redstone_ore_interact(&mut level, 4, 64, 4));
    // use：interact 后返回基类 false（不吞掉物品使用）
    let mut level2 = lvl();
    level2.set_tile_and_data(5, 64, 4, REDSTONE_ORE_ID as i32, 0);
    assert!(!redstone_ore_use(&mut level2, 5, 64, 4));
    assert_eq!(level2.get_tile(5, 64, 4), REDSTONE_ORE_LIT_ID as i32);
}

/// PORT-NET-102：容器类 `Tile::use`（源 openContainer/startCrafting/openFurnace/startStonecutting 空桩）→ true。
#[test]
fn container_use_tile_covers_container_ids() {
    let mut level = lvl();
    for (i, id) in [
        CHEST_ID,
        WORKBENCH_ID,
        FURNACE_ID,
        FURNACE_LIT_ID,
        STONECUTTER_ID,
    ]
    .iter()
    .enumerate()
    {
        level.set_tile_and_data(4 + i as i32, 64, 4, *id as i32, 0);
        assert!(container_use_tile(&level, 4 + i as i32, 64, 4), "id {id}");
    }
    level.set_tile_and_data(12, 64, 4, 54 + 1, 0);
    assert!(!container_use_tile(&level, 12, 64, 4));
}
