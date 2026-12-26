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
