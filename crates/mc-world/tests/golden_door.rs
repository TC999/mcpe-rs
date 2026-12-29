//! 门方块交互 golden 测试（PORT-NET-100）：`DoorTile::use` / `setOpen`。
//! 对拍基准：`DoorTile.cpp:110-149`、`collision.rs::door_composite_data`（DoorTile.cpp:214-230）。

use mc_world::level::Level;
use mc_world::tile_door::*;

fn door_level() -> Level {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    level
}

#[test]
fn door_use_toggles_lower_data_and_sound() {
    let mut level = door_level();
    // 下格木门 dir0 关闭；上格 UPPER_BIT(8)、无铰链 bit0
    level.set_tile_and_data(4, 64, 4, DOOR_WOOD_ID as i32, 0);
    level.set_tile_and_data(4, 65, 4, DOOR_WOOD_ID as i32, 8);
    let (handled, changed, sound) = use_tile(&mut level, 4, 64, 4);
    assert!(handled);
    assert!(sound);
    assert_eq!(changed, Some((4, 64, 4)));
    assert_eq!(level.get_data(4, 64, 4), 4, "关闭位 0 → 4");
    assert_eq!(level.get_data(4, 65, 4), 8, "上格数据不变");
    // 再次使用 → 关闭
    let (handled, changed, sound) = use_tile(&mut level, 4, 64, 4);
    assert!(handled && sound);
    assert_eq!(changed, Some((4, 64, 4)));
    assert_eq!(level.get_data(4, 64, 4), 0);
    // 从上格使用 → 仍写回下格坐标（y-1），数据切换
    let (handled, changed, sound) = use_tile(&mut level, 4, 65, 4);
    assert!(handled && sound);
    assert_eq!(changed, Some((4, 64, 4)));
    assert_eq!(level.get_data(4, 64, 4), 4);
    assert_eq!(level.get_data(4, 65, 4), 8, "上格数据不变");
}

#[test]
fn door_use_keeps_direction_and_hinge_bits() {
    let mut level = door_level();
    // 下格 dir=3 + open=0 → 3；上格 upper|hinge(1) = 9
    level.set_tile_and_data(4, 64, 4, DOOR_WOOD_ID as i32, 3);
    level.set_tile_and_data(4, 65, 4, DOOR_WOOD_ID as i32, 9);
    let (handled, changed, sound) = use_tile(&mut level, 4, 64, 4);
    assert!(handled && sound);
    assert_eq!(changed, Some((4, 64, 4)));
    assert_eq!(level.get_data(4, 64, 4), 7, "dir3 | open4");
    // 上格使用：lower_data = composite & 7 = 7；7 ^ 4 = 3
    let (handled, changed, sound) = use_tile(&mut level, 4, 65, 4);
    assert!(handled && sound);
    assert_eq!(changed, Some((4, 64, 4)));
    assert_eq!(level.get_data(4, 64, 4), 3);
}

#[test]
fn door_iron_returns_true_without_changes_or_sound() {
    let mut level = door_level();
    level.set_tile_and_data(4, 64, 4, DOOR_IRON_ID as i32, 0);
    level.set_tile_and_data(4, 65, 4, DOOR_IRON_ID as i32, 8);
    let (handled, changed, sound) = use_tile(&mut level, 4, 64, 4);
    assert!(handled, "源 material==metal → return true");
    assert_eq!(changed, None);
    assert!(!sound);
    assert_eq!(level.get_data(4, 64, 4), 0, "数据不变");
}

#[test]
fn use_tile_non_door_returns_false() {
    let mut level = door_level();
    level.set_tile_and_data(4, 64, 4, 1, 0);
    assert_eq!(use_tile(&mut level, 4, 64, 4), (false, None, false));
}

#[test]
fn door_set_open_respects_desired_state() {
    let mut level = door_level();
    level.set_tile_and_data(4, 64, 4, DOOR_WOOD_ID as i32, 0);
    level.set_tile_and_data(4, 65, 4, DOOR_WOOD_ID as i32, 8);
    assert_eq!(
        set_open(&mut level, 4, 64, 4, false),
        (None, false),
        "已关闭"
    );
    assert_eq!(
        set_open(&mut level, 4, 64, 4, true),
        (Some((4, 64, 4)), true)
    );
    assert_eq!(level.get_data(4, 64, 4), 4);
    assert_eq!(
        set_open(&mut level, 4, 64, 4, true),
        (None, false),
        "已打开"
    );
    // 从上格 setOpen(false) → 写下格
    assert_eq!(
        set_open(&mut level, 4, 65, 4, false),
        (Some((4, 64, 4)), true)
    );
    assert_eq!(level.get_data(4, 64, 4), 0);
}
