//! Chest/Sign golden 测试（PORT-WORLD-031）：NBT round-trip + 动画状态机 + 变异。

use mc_core::nbt::Tag;
use mc_world::item_instance::ItemInstance;
use mc_world::tile_entity::chest::{ChestLevel, ChestTileEntity, ITEMS_SIZE};
use mc_world::tile_entity::sign::{SignTileEntity, MAX_LINE_LENGTH};

/// 记录型 Level。
struct RecChestLevel {
    open_events: Vec<i32>,
    sounds: Vec<String>,
}
impl RecChestLevel {
    fn new() -> Self {
        RecChestLevel {
            open_events: Vec::new(),
            sounds: Vec::new(),
        }
    }
}
impl ChestLevel for RecChestLevel {
    fn tile_event_open_count(&mut self, _x: i32, _y: i32, _z: i32, count: i32) {
        self.open_events.push(count);
    }
    fn play_sound(&mut self, name: &str) {
        self.sounds.push(name.to_string());
    }
}

#[test]
fn chest_nbt_roundtrip() {
    let mut c = ChestTileEntity::new();
    c.base.x = 10;
    c.base.y = 65;
    c.base.z = -3;
    c.container.items[0] = Some(ItemInstance::new(264, 3, 0));
    c.container.items[26] = Some(ItemInstance::new(288, 1, 0));
    let mut map = std::collections::BTreeMap::new();
    assert!(c.save(&mut map));
    let root = Tag::Compound(map);
    let bytes = mc_core::nbt::encode("", &root);
    let (_, decoded) = mc_core::nbt::decode(&bytes).expect("decode");
    let Tag::Compound(decoded_map) = &decoded else {
        panic!("compound");
    };
    let mut c2 = ChestTileEntity::new();
    c2.load(decoded_map);
    assert_eq!(c2.base.x, 10);
    assert_eq!(c2.base.y, 65);
    assert_eq!(c2.base.z, -3);
    assert_eq!(c2.container.items[0].unwrap().id, 264);
    assert_eq!(c2.container.items[0].unwrap().count, 3);
    assert_eq!(c2.container.items[26].unwrap().id, 288);
    assert!(c2.container.items[1].is_none());
}

#[test]
fn chest_load_without_items_keeps_state() {
    // 源 :81-82：无 "Items" 键 → 直接 return（不清空）
    let mut c = ChestTileEntity::new();
    c.container.items[5] = Some(ItemInstance::new(264, 2, 0));
    let mut map = std::collections::BTreeMap::new();
    map.insert("id".to_string(), Tag::String("Chest".to_string()));
    map.insert("x".to_string(), Tag::Int(0));
    map.insert("y".to_string(), Tag::Int(0));
    map.insert("z".to_string(), Tag::Int(0));
    c.load(&map);
    assert!(c.container.items[5].is_some(), "无 Items 键不应清空");
}

#[test]
fn chest_should_save() {
    let mut c = ChestTileEntity::new();
    assert!(!c.should_save()); // 全空
    c.container.items[0] = Some(ItemInstance::new(260, 1, 0));
    assert!(c.should_save());
    // isNull 实例不算非空（源 :73 的 ->isNull() 检查）
    c.container.items[0] = None;
    c.container.items[1] = Some(ItemInstance::null());
    assert!(!c.should_save());
}

#[test]
fn chest_misc() {
    let c = ChestTileEntity::new();
    assert_eq!(c.container_size(), 27);
    assert_eq!(c.max_stack_size(), 64);
    assert_eq!(c.name(), "container.chest");
    assert_eq!(ITEMS_SIZE, 27);
}

#[test]
fn chest_openness_animation() {
    let mut c = ChestTileEntity::new();
    let mut level = RecChestLevel::new();
    c.start_open(&mut level, 0, 0, 0);
    assert_eq!(c.open_count, 1);
    assert_eq!(level.open_events, vec![1]);
    // 10 tick：openness 0 → 1.0（步进 0.10，钳 1）
    for _ in 0..9 {
        c.tick(&mut level, 0, 0, 0);
    }
    assert!(
        (c.openness - 0.9).abs() < 1e-6,
        "openness 0.9: {}",
        c.openness
    );
    c.tick(&mut level, 0, 0, 0);
    assert_eq!(c.openness, 1.0, "钳 1");
    // stopOpen → openCount=0 → openness 回落
    c.stop_open(&mut level, 0, 0, 0);
    assert_eq!(c.open_count, 0);
    for _ in 0..9 {
        c.tick(&mut level, 0, 0, 0);
    }
    assert!((c.openness - 0.1).abs() < 1e-6, "回落 0.1: {}", c.openness);
    c.tick(&mut level, 0, 0, 0);
    assert_eq!(c.openness, 0.0, "钳 0");
    // 音效：开（openness==0 时 openCount>0）与关（跨越 0.5）
    assert!(level.sounds.contains(&"random.chestopen".to_string()));
    assert!(level.sounds.contains(&"random.chestclosed".to_string()));
}

#[test]
fn chest_trigger_event() {
    let mut c = ChestTileEntity::new();
    c.trigger_event(1, 3); // EVENT_SET_OPEN_COUNT=1
    assert_eq!(c.open_count, 3);
    c.trigger_event(0, 99); // 非 OPEN_COUNT 事件忽略
    assert_eq!(c.open_count, 3);
}

#[test]
fn sign_nbt_roundtrip() {
    let mut s = SignTileEntity::new();
    s.base.x = -5;
    s.messages[0] = "line one".to_string();
    s.messages[1] = String::new();
    s.messages[2] = "third".to_string();
    s.messages[3] = String::new();
    let mut map = std::collections::BTreeMap::new();
    assert!(s.save(&mut map));
    let root = Tag::Compound(map);
    let bytes = mc_core::nbt::encode("", &root);
    let (_, decoded) = mc_core::nbt::decode(&bytes).expect("decode");
    let Tag::Compound(decoded_map) = &decoded else {
        panic!("compound");
    };
    let mut s2 = SignTileEntity::new();
    s2.load(decoded_map);
    assert_eq!(s2.base.x, -5);
    assert_eq!(s2.messages[0], "line one");
    assert_eq!(s2.messages[1], "");
    assert_eq!(s2.messages[2], "third");
    // load 后 editable=false（源 :24）
    assert!(!s2.editable);
}

#[test]
fn sign_truncation() {
    // ASCII 15 字节内不截断
    let mut s = SignTileEntity::new();
    let mut map = std::collections::BTreeMap::new();
    map.insert("id".to_string(), Tag::String("Sign".to_string()));
    map.insert("x".to_string(), Tag::Int(0));
    map.insert("y".to_string(), Tag::Int(0));
    map.insert("z".to_string(), Tag::Int(0));
    map.insert(
        "Text1".to_string(),
        Tag::String("abcdefghijklmno".to_string()),
    );
    s.load(&map);
    assert_eq!(s.messages[0].len(), 15);
    // ASCII 16 字节 → 截到 15
    map.insert(
        "Text1".to_string(),
        Tag::String("abcdefghijklmnop".to_string()),
    );
    s.load(&map);
    assert_eq!(s.messages[0], "abcdefghijklmno");
    // UTF-8 多字节：5 个中文 = 15 字节不截断；6 个 = 18 字节截到 4 字符（12 字节）
    map.insert("Text1".to_string(), Tag::String("中文中文中文".to_string()));
    s.load(&map);
    assert_eq!(s.messages[0].len(), 15);
    map.insert(
        "Text1".to_string(),
        Tag::String("中文中文中文中".to_string()),
    );
    s.load(&map);
    assert_eq!(s.messages[0], "中文中文中"); // 15 字节边界 = 5 个完整中文
}

#[test]
fn sign_misc() {
    let s = SignTileEntity::new();
    assert!(s.should_save()); // 恒 true
    assert!(s.is_editable()); // 构造 true
    assert_eq!(s.selected_line, -1);
    assert_eq!(MAX_LINE_LENGTH, 15);
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_chest_should_save_missing_isnull() {
    // 缺陷：shouldSave 漏 ->isNull() 检查（isNull 实例也算非空）。
    let mut c = ChestTileEntity::new();
    c.container.items[0] = Some(ItemInstance::null());
    assert!(!c.should_save());
}

#[test]
fn mutation_chest_load_clears_without_items() {
    // 缺陷：load 无 "Items" 键时清空现有物品（源直接 return）。
    let mut c = ChestTileEntity::new();
    c.container.items[5] = Some(ItemInstance::new(264, 2, 0));
    let mut map = std::collections::BTreeMap::new();
    map.insert("id".to_string(), Tag::String("Chest".to_string()));
    map.insert("x".to_string(), Tag::Int(0));
    map.insert("y".to_string(), Tag::Int(0));
    map.insert("z".to_string(), Tag::Int(0));
    c.load(&map);
    assert!(c.container.items[5].is_some());
}

#[test]
fn mutation_sign_truncation_missing() {
    // 缺陷：load 漏 15 字节截断。
    let mut s = SignTileEntity::new();
    let mut map = std::collections::BTreeMap::new();
    map.insert("id".to_string(), Tag::String("Sign".to_string()));
    map.insert("x".to_string(), Tag::Int(0));
    map.insert("y".to_string(), Tag::Int(0));
    map.insert("z".to_string(), Tag::Int(0));
    map.insert(
        "Text1".to_string(),
        Tag::String("abcdefghijklmnop".to_string()),
    );
    s.load(&map);
    assert_eq!(s.messages[0].len(), 15);
}

#[test]
fn mutation_sign_editable_after_load() {
    // 缺陷：load 后 editable 保持 true（源先置 false）。
    let mut s = SignTileEntity::new();
    let mut map = std::collections::BTreeMap::new();
    map.insert("id".to_string(), Tag::String("Sign".to_string()));
    map.insert("x".to_string(), Tag::Int(0));
    map.insert("y".to_string(), Tag::Int(0));
    map.insert("z".to_string(), Tag::Int(0));
    s.load(&map);
    assert!(!s.editable);
}

#[test]
fn mutation_openness_direction_reversed() {
    // 缺陷：openness 步进方向反（openCount>0 时应增）。
    let mut c = ChestTileEntity::new();
    let mut level = RecChestLevel::new();
    c.start_open(&mut level, 0, 0, 0);
    c.tick(&mut level, 0, 0, 0);
    assert!(c.openness > 0.0, "openness 应增");
}

#[test]
fn mutation_openness_clamp_missing() {
    // 缺陷：openness 上限钳制漏（>1.0 不钳）。
    let mut c = ChestTileEntity::new();
    let mut level = RecChestLevel::new();
    c.start_open(&mut level, 0, 0, 0);
    for _ in 0..15 {
        c.tick(&mut level, 0, 0, 0);
    }
    assert_eq!(c.openness, 1.0);
}
