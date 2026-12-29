//! Storage golden 测试（PORT-WORLD-038）：RegionFile round-trip + level.dat 轮转 + 变异。

use mc_core::nbt::Tag;
use mc_world::level_data::{GameType, LevelData};
use mc_world::storage::level_dat::{
    read_level_data, read_player_data, save_level_data, write_player_data, FN_LEVEL_DAT,
    FN_LEVEL_DAT_NEW, FN_LEVEL_DAT_OLD,
};
use mc_world::storage::region_file::RegionFile;
use std::collections::BTreeMap;

/// 每测试独立临时目录。
fn temp_dir(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("mcpers_test_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_str().unwrap().to_string()
}

#[test]
fn region_file_new_creates_header() {
    let dir = temp_dir("hdr");
    let mut rf = RegionFile::new(&dir);
    assert!(rf.open());
    rf.close();
    // chunks.dat 创建：header = 4096 字节全零（1024 int）
    let meta = std::fs::metadata(format!("{}/chunks.dat", dir)).unwrap();
    assert_eq!(meta.len(), 4096);
    let bytes = std::fs::read(format!("{}/chunks.dat", dir)).unwrap();
    assert!(bytes.iter().all(|&b| b == 0));
}

#[test]
fn region_file_roundtrip() {
    let dir = temp_dir("rt");
    let mut rf = RegionFile::new(&dir);
    assert!(rf.open());
    let data_a = vec![0xAAu8; 100];
    let data_b = vec![0xBBu8; 5000]; // 跨 2 扇区
    assert!(rf.write_chunk(0, 0, &data_a));
    assert!(rf.write_chunk(1, 2, &data_b));
    rf.close();

    // 重开读回
    let mut rf2 = RegionFile::new(&dir);
    assert!(rf2.open());
    assert_eq!(rf2.read_chunk(0, 0).unwrap(), data_a);
    assert_eq!(rf2.read_chunk(1, 2).unwrap(), data_b);
    // 未写的 chunk → None
    assert!(rf2.read_chunk(31, 31).is_none());
}

#[test]
fn region_file_reuse_same_size() {
    let dir = temp_dir("reuse");
    let mut rf = RegionFile::new(&dir);
    assert!(rf.open());
    let data = vec![1u8; 100];
    assert!(rf.write_chunk(3, 4, &data));
    let offset1 = rf.offsets[3 + 4 * 32];
    // 同尺寸重写 → 原位（offset 不变）
    let data2 = vec![2u8; 100];
    assert!(rf.write_chunk(3, 4, &data2));
    assert_eq!(rf.offsets[3 + 4 * 32], offset1, "原位覆盖 offset 不变");
    assert_eq!(rf.read_chunk(3, 4).unwrap(), data2);
}

#[test]
fn region_file_grow_triggers_relocation() {
    let dir = temp_dir("grow");
    let mut rf = RegionFile::new(&dir);
    assert!(rf.open());
    // 小 chunk 在 (0,0)（1 扇区），另一个在 (1,1)（1 扇区）
    let small = vec![1u8; 10];
    assert!(rf.write_chunk(0, 0, &small));
    assert!(rf.write_chunk(1, 1, &small));
    let offset00 = rf.offsets[0];
    // (0,0) 长大 → 需 2 扇区 → 原位置不够 → 重定位
    let big = vec![2u8; 4200]; // 4204/4096+1 = 2 扇区
    assert!(rf.write_chunk(0, 0, &big));
    assert_ne!(rf.offsets[0] >> 8, offset00 >> 8, "重定位");
    assert_eq!(rf.read_chunk(0, 0).unwrap(), big);
    assert_eq!(rf.read_chunk(1, 1).unwrap(), small, "邻居不受影响");
}

#[test]
fn region_file_oversize_rejected() {
    let dir = temp_dir("big");
    let mut rf = RegionFile::new(&dir);
    assert!(rf.open());
    // sectorsNeeded > 256：data > 256*4096
    let huge = vec![0u8; 256 * 4096];
    assert!(!rf.write_chunk(0, 0, &huge), "超限拒绝");
}

#[test]
fn level_dat_roundtrip() {
    let dir = temp_dir("dat");
    let mut ld = LevelData::new(25);
    ld.seed = 987654321;
    ld.time = 12345;
    ld.level_name = "RoundTrip".to_string();
    ld.game_type = GameType::Survival;
    ld.set_spawn(7, 68, 9);
    let mut player: BTreeMap<String, Tag> = BTreeMap::new();
    player.insert("Health".to_string(), Tag::Short(19));
    player.insert("Score".to_string(), Tag::Int(42));
    save_level_data(&dir, &mut ld, Some(&player), 3, 1700000000);

    // 轮转产物
    assert!(std::path::Path::new(&format!("{}/{}", dir, FN_LEVEL_DAT)).exists());
    assert!(
        !std::path::Path::new(&format!("{}/{}", dir, FN_LEVEL_DAT_NEW)).exists(),
        "tmp 消失"
    );
    // 二次保存 → level.dat_old 出现
    let mut ld2 = LevelData::new(25);
    assert!(read_level_data(&dir, &mut ld2));
    save_level_data(&dir, &mut ld2, Some(&player), 3, 1700000001);
    assert!(
        std::path::Path::new(&format!("{}/{}", dir, FN_LEVEL_DAT_OLD)).exists(),
        "old 备份"
    );

    // 读回全等
    let mut ld3 = LevelData::new(25);
    assert!(read_level_data(&dir, &mut ld3));
    assert_eq!(ld3.seed, 987654321);
    assert_eq!(ld3.time, 12345);
    assert_eq!(ld3.level_name, "RoundTrip");
    assert_eq!(ld3.game_type, GameType::Survival);
    assert!(ld3.spawn_mobs);
    assert_eq!(ld3.x_spawn, 7);
    assert_eq!(ld3.y_spawn, 68);
    assert_eq!(ld3.z_spawn, 9);
    let pt = ld3.loaded_player_tag.expect("Player compound");
    assert_eq!(pt.get("Score"), Some(&Tag::Int(42)));
}

#[test]
fn level_dat_fallback_to_old() {
    let dir = temp_dir("old");
    let mut ld = LevelData::new(25);
    ld.seed = 42;
    // 两次保存（第一次 dat 不存在无轮转；第二次产生 level.dat_old）
    save_level_data(&dir, &mut ld, None, 3, 1700000000);
    save_level_data(&dir, &mut ld, None, 3, 1700000001);
    // 删 level.dat → 回退 level.dat_old
    std::fs::remove_file(format!("{}/{}", dir, FN_LEVEL_DAT)).unwrap();
    let mut ld2 = LevelData::new(25);
    assert!(read_level_data(&dir, &mut ld2));
    assert_eq!(ld2.seed, 42);
}

#[test]
fn level_dat_size_guard() {
    let dir = temp_dir("guard");
    // 写损坏文件：size=99999 超过 payload
    let mut bad = Vec::new();
    bad.extend(3i32.to_le_bytes());
    bad.extend(99999i32.to_le_bytes());
    bad.extend([1u8, 2, 3]);
    std::fs::write(format!("{}/{}", dir, FN_LEVEL_DAT), &bad).unwrap();
    let mut ld = LevelData::new(25);
    // 源语义：文件打开成功即 true（数据未载）
    assert!(read_level_data(&dir, &mut ld));
    assert_eq!(ld.seed, 0, "数据未载");
}

#[test]
fn player_dat_roundtrip() {
    let dir = temp_dir("pd");
    let mut player: BTreeMap<String, Tag> = BTreeMap::new();
    player.insert("Health".to_string(), Tag::Short(20));
    player.insert(
        "Inventory".to_string(),
        Tag::List {
            element_type: mc_core::nbt::TagType::Compound,
            items: vec![],
        },
    );
    let path = format!("{}/player.dat", dir);
    assert!(write_player_data(&path, &player, 3));
    let back = read_player_data(&path).unwrap();
    assert_eq!(back.get("Health"), Some(&Tag::Short(20)));
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_sectors_formula_missing_plus_one() {
    // 缺陷：sectorsNeeded 漏 +1（size 恰好整除 4096 时少 1 扇区）。
    // 4096 字节数据 → size=4100 → 需要 2 扇区（源公式 4100/4096+1=2）；漏 +1 得 1 → 数据截断。
    let dir = temp_dir("mut1");
    let mut rf = RegionFile::new(&dir);
    assert!(rf.open());
    let data = vec![9u8; 4096]; // size=4100
    assert!(rf.write_chunk(0, 0, &data));
    rf.close();
    let mut rf2 = RegionFile::new(&dir);
    assert!(rf2.open());
    assert_eq!(rf2.read_chunk(0, 0).unwrap(), data, "完整读回");
}

#[test]
fn mutation_offset_writeback_missing() {
    // 缺陷：offset 表单条写回漏（重开后 offset 丢失）。
    let dir = temp_dir("mut2");
    let mut rf = RegionFile::new(&dir);
    assert!(rf.open());
    let data = vec![1u8; 10];
    assert!(rf.write_chunk(2, 3, &data));
    rf.close();
    let mut rf2 = RegionFile::new(&dir);
    assert!(rf2.open());
    assert_eq!(rf2.read_chunk(2, 3).unwrap(), data);
}

#[test]
fn mutation_rotation_order() {
    // 缺陷：三层轮转顺序错（先删 old 再 rename dat，dat 丢失后无备份）。
    let dir = temp_dir("mut3");
    let mut ld = LevelData::new(25);
    ld.seed = 7;
    save_level_data(&dir, &mut ld, None, 3, 1);
    save_level_data(&dir, &mut ld, None, 3, 2);
    // 两次保存后：level.dat 与 level.dat_old 都在
    assert!(std::path::Path::new(&format!("{}/{}", dir, FN_LEVEL_DAT)).exists());
    assert!(std::path::Path::new(&format!("{}/{}", dir, FN_LEVEL_DAT_OLD)).exists());
}

#[test]
fn mutation_size_guard_missing() {
    // 缺陷：size 越界不拒绝（越界读取 panic 或载入垃圾）。
    let dir = temp_dir("mut4");
    let mut bad = Vec::new();
    bad.extend(3i32.to_le_bytes());
    bad.extend(99999i32.to_le_bytes());
    std::fs::write(format!("{}/{}", dir, FN_LEVEL_DAT), &bad).unwrap();
    let mut ld = LevelData::new(25);
    assert!(read_level_data(&dir, &mut ld));
    assert_eq!(ld.seed, 0);
}

#[test]
fn mutation_platform_key_lost() {
    // 缺陷：Platform 键丢失（037 的 setTagData 回归）。
    let ld = LevelData::new(25);
    let mut tag = BTreeMap::new();
    ld.set_tag_data(&mut tag, None, 1);
    assert_eq!(tag.get("Platform"), Some(&Tag::Int(2)));
}

#[test]
fn mutation_sector0_occupied_missing() {
    // 缺陷：sector 0 占用标记漏（header 区被数据占用）。
    let dir = temp_dir("mut6");
    let mut rf = RegionFile::new(&dir);
    assert!(rf.open());
    let data = vec![1u8; 10];
    assert!(rf.write_chunk(0, 0, &data));
    // 第一个 chunk 不应在 sector 0（header 区）
    let offset = rf.offsets[0] as usize;
    assert_ne!(offset >> 8, 0, "sector 0 是 header 不可用");
}

#[test]
fn region_chunk_roundtrip() {
    let dir = temp_dir("chunkrt");
    let mut rf = RegionFile::new(&dir);
    assert!(rf.open());
    // 两个不同图案的 chunk
    let mut c1 = mc_world::chunk::ChunkData::new();
    for i in 0..c1.blocks.len() {
        c1.blocks[i] = (i % 251) as u8;
    }
    let mut c2 = mc_world::chunk::ChunkData::new();
    for i in 0..c2.blocks.len() {
        c2.blocks[i] = ((i * 7) % 251) as u8;
    }
    c2.data.data[100] = 5;
    assert!(mc_world::storage::level_dat::save_chunk_to_region(
        &mut rf, &c1, 0, 0
    ));
    assert!(mc_world::storage::level_dat::save_chunk_to_region(
        &mut rf, &c2, 5, 9
    ));
    rf.close();

    // 重开读回全等
    let mut rf2 = RegionFile::new(&dir);
    assert!(rf2.open());
    let back1 = mc_world::storage::level_dat::load_chunk_from_region(&mut rf2, 0, 0).unwrap();
    let back2 = mc_world::storage::level_dat::load_chunk_from_region(&mut rf2, 5, 9).unwrap();
    assert_eq!(back1.blocks, c1.blocks);
    assert_eq!(back1.data, c1.data);
    assert_eq!(back2.blocks, c2.blocks);
    assert_eq!(back2.data, c2.data);
    // 未写 chunk → None
    assert!(mc_world::storage::level_dat::load_chunk_from_region(&mut rf2, 31, 31).is_none());
}
