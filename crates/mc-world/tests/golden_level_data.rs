//! LevelData golden 测试（PORT-WORLD-037）：默认值 + NBT 键集 + round-trip + clamp + 变异。

use mc_core::nbt::Tag;
use mc_world::level_data::{clamp_xz, clamp_y, GameType, LevelData, PlayerData};
use std::collections::BTreeMap;

const EPOCH: i64 = 1700000000;

#[test]
fn level_data_defaults() {
    let ld = LevelData::new(25);
    // 构造默认值（LevelData.cpp:3-20）
    assert_eq!(ld.x_spawn, 128);
    assert_eq!(ld.y_spawn, 64);
    assert_eq!(ld.z_spawn, 128);
    assert_eq!(ld.seed, 0);
    assert_eq!(ld.last_played, 0);
    assert_eq!(ld.time, 0);
    assert_eq!(ld.dimension, 0); // NORMAL
    assert_eq!(ld.player_data_version, -1);
    assert_eq!(ld.storage_version, 0);
    assert_eq!(ld.game_type, GameType::Default);
    assert!(!ld.spawn_mobs, "Default 非 Survival → false");
    assert_eq!(ld.generator_version, 25);
    assert!(ld.loaded_player_tag.is_none());
}

#[test]
fn set_tag_data_keys() {
    let mut ld = LevelData::new(25);
    ld.seed = 1234567890123;
    ld.level_name = "TestLevel".to_string();
    ld.storage_version = 3;
    ld.time = 999;
    ld.size_on_disk = 42;
    let mut tag = BTreeMap::new();
    ld.set_tag_data(&mut tag, None, EPOCH);
    // 键集全对拍（含 Platform=2 硬编码）
    assert_eq!(tag.get("RandomSeed"), Some(&Tag::Long(1234567890123)));
    assert_eq!(tag.get("GameType"), Some(&Tag::Int(0)));
    assert_eq!(tag.get("SpawnX"), Some(&Tag::Int(128)));
    assert_eq!(tag.get("SpawnY"), Some(&Tag::Int(64)));
    assert_eq!(tag.get("SpawnZ"), Some(&Tag::Int(128)));
    assert_eq!(tag.get("Time"), Some(&Tag::Long(999)));
    assert_eq!(tag.get("SizeOnDisk"), Some(&Tag::Long(42)));
    assert_eq!(tag.get("LastPlayed"), Some(&Tag::Long(EPOCH)));
    assert_eq!(
        tag.get("LevelName"),
        Some(&Tag::String("TestLevel".to_string()))
    );
    assert_eq!(tag.get("StorageVersion"), Some(&Tag::Int(3)));
    assert_eq!(tag.get("Platform"), Some(&Tag::Int(2)), "Platform 硬编码 2");
    assert!(!tag.contains_key("Player"), "无 playerTag 不写 Player");
}

#[test]
fn level_data_nbt_roundtrip() {
    let mut ld = LevelData::new(25);
    ld.seed = 555;
    ld.time = 777;
    ld.level_name = "World".to_string();
    ld.game_type = GameType::Survival;
    ld.set_spawn(10, 70, 20);
    // Player compound
    let mut player: BTreeMap<String, Tag> = BTreeMap::new();
    player.insert("Health".to_string(), Tag::Short(18));
    let mut tag = BTreeMap::new();
    ld.set_tag_data(&mut tag, Some(&player), EPOCH);
    // encode/decode → getTagData
    let root = Tag::Compound(tag);
    let bytes = mc_core::nbt::encode("", &root);
    let (_, decoded) = mc_core::nbt::decode(&bytes).expect("decode");
    let Tag::Compound(m2) = &decoded else {
        panic!("compound");
    };
    let mut ld2 = LevelData::new(25);
    ld2.get_tag_data(m2);
    assert_eq!(ld2.seed, 555);
    assert_eq!(ld2.time, 777);
    assert_eq!(ld2.level_name, "World");
    assert_eq!(ld2.game_type, GameType::Survival);
    // spawnMobs 重算（Survival → true）
    assert!(ld2.spawn_mobs, "Survival → spawnMobs=true");
    assert_eq!(ld2.x_spawn, 10);
    assert_eq!(ld2.y_spawn, 70);
    assert_eq!(ld2.z_spawn, 20);
    // lastPlayed 从 NBT 读回（写入的 EPOCH）
    assert_eq!(ld2.last_played, EPOCH as i32);
    // Player compound 保留
    let pt = ld2.loaded_player_tag.expect("Player compound 保留");
    assert_eq!(pt.get("Health"), Some(&Tag::Short(18)));
}

#[test]
fn level_data_spawn_mobs_recalc() {
    // Default 构造 → false；getTagData(Survival) → true；getTagData(Creative) → false
    let mut ld = LevelData::new(25);
    assert!(!ld.spawn_mobs);
    let mut tag = BTreeMap::new();
    tag.insert("GameType".to_string(), Tag::Int(1)); // Survival
    ld.get_tag_data(&tag);
    assert!(ld.spawn_mobs);
    let mut tag2 = BTreeMap::new();
    tag2.insert("GameType".to_string(), Tag::Int(2)); // Creative
    ld.get_tag_data(&tag2);
    assert!(!ld.spawn_mobs);
}

#[test]
fn player_data_clamps() {
    let pd = PlayerData {
        pos: (0.0, 200.0, 300.0),  // x<4、y>126、z>252
        motion: (50.0, -0.5, 3.0), // |mx|>10
        x_rot: 500000.0,
        y_rot: -45.0,
        fall_distance: 2.0,
        on_fire: 10,
        air_supply: 300,
        on_ground: true,
    };
    let (x, y, z, mx, my, mz, xr, yr, fd, fire, air, og) = pd.load_player_values();
    assert_eq!(x, 4.0, "x 钳 4");
    assert_eq!(y, 126.0, "y 钳 126");
    assert_eq!(z, 252.0, "z 钳 252");
    assert_eq!(mx, 0.0, "|mx|>10 清零");
    assert_eq!(my, -0.5);
    assert_eq!(mz, 3.0);
    assert_eq!(xr, 100000.0, "rot 钳");
    assert_eq!(yr, -45.0);
    assert_eq!(fd, 2.0);
    assert_eq!(fire, 10);
    assert_eq!(air, 300);
    assert!(og);
}

#[test]
fn clamp_helpers() {
    assert_eq!(clamp_xz(3.0), 4.0);
    assert_eq!(clamp_xz(100.0), 100.0);
    assert_eq!(clamp_xz(300.0), 252.0);
    assert_eq!(clamp_y(2.0), 4.0);
    assert_eq!(clamp_y(64.0), 64.0);
    assert_eq!(clamp_y(200.0), 126.0);
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_platform_missing() {
    // 缺陷：Platform 硬编码 2 漏写。
    let ld = LevelData::new(25);
    let mut tag = BTreeMap::new();
    ld.set_tag_data(&mut tag, None, EPOCH);
    assert_eq!(tag.get("Platform"), Some(&Tag::Int(2)));
}

#[test]
fn mutation_spawn_mobs_recalc_missing() {
    // 缺陷：getTagData 漏 spawnMobs 重算。
    let mut ld = LevelData::new(25);
    let mut tag = BTreeMap::new();
    tag.insert("GameType".to_string(), Tag::Int(1));
    ld.get_tag_data(&tag);
    assert!(ld.spawn_mobs);
}

#[test]
fn mutation_player_tag_lost() {
    // 缺陷：getTagData 漏 Player compound 保留。
    let mut ld = LevelData::new(25);
    let mut tag = BTreeMap::new();
    let mut player: BTreeMap<String, Tag> = BTreeMap::new();
    player.insert("Health".to_string(), Tag::Short(20));
    tag.insert("Player".to_string(), Tag::Compound(player));
    ld.get_tag_data(&tag);
    assert!(ld.loaded_player_tag.is_some());
}

#[test]
fn mutation_player_data_y_clamp() {
    // 缺陷：PlayerData y 钳 126 写 128。
    let pd = PlayerData {
        pos: (100.0, 200.0, 100.0),
        ..Default::default()
    };
    let (x, y, z, _, _, _, _, _, _, _, _, _) = pd.load_player_values();
    assert_eq!(x, 100.0);
    assert_eq!(y, 126.0);
    assert_eq!(z, 100.0);
}

#[test]
fn mutation_motion_clamp_missing() {
    // 缺陷：motion |v|>10 清零漏。
    let pd = PlayerData {
        pos: (100.0, 64.0, 100.0),
        motion: (50.0, 0.0, 0.0),
        ..Default::default()
    };
    let (_, _, _, mx, _, _, _, _, _, _, _, _) = pd.load_player_values();
    assert_eq!(mx, 0.0);
}

#[test]
fn mutation_gametype_wrong() {
    // 缺陷：GameType 枚举序错（Survival 写 2）。
    let mut ld = LevelData::new(25);
    ld.game_type = GameType::Survival;
    let mut tag = BTreeMap::new();
    ld.set_tag_data(&mut tag, None, EPOCH);
    assert_eq!(tag.get("GameType"), Some(&Tag::Int(1)));
}
