//! LevelChunk Entities/TileEntities 段 + entities.dat 存档闭环测试（PORT-WORLD-043）。
//!
//! 对拍基准：LevelChunk.cpp:405-437/469-543/578-627、ExternalFileLevelStorage.cpp:455-595、
//! TileEntity.cpp:18-110、NetherReactorTileEntity.cpp:75-96。

use mc_core::nbt::Tag;
use mc_core::random::Random;
use mc_world::entity::mob::kinds::mob_types;
use mc_world::entity::mob::kinds::{spawn_pig, spawn_zombie};
use mc_world::entity::EntityIdCounter;
use mc_world::phys::aabb::AABB;
use mc_world::storage::entities_dat::{
    classify_entity_id, encode_entity_lists, encode_entity_tags, mob_type_supported,
    object_type_supported, read_entities_dat, write_entities_dat, ChunkEntities, EntityIdKind,
    StoredTileEntity, ENTITIES_DAT_NAME, ENTITIES_HEADER, ENTITIES_VERSION,
};
use mc_world::tile_entity::chest::ChestTileEntity;
use mc_world::tile_entity::nether_reactor::NetherReactorTileEntity;
use mc_world::tile_entity::sign::SignTileEntity;
use mc_world::tile_entity::{tile_entity_type, FurnaceTileEntity};
use std::collections::BTreeMap;

fn temp_dir(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("mcpers_ent_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_str().unwrap().to_string()
}

/// 把两段标签重新装回 Compound{Entities, TileEntities} 以便字节比较。
fn wrap_lists(
    entities: &[BTreeMap<String, Tag>],
    tile_entities: &[BTreeMap<String, Tag>],
) -> BTreeMap<String, Tag> {
    let mut base: BTreeMap<String, Tag> = BTreeMap::new();
    base.insert(
        "Entities".to_string(),
        Tag::List {
            element_type: mc_core::nbt::TagType::Compound,
            items: entities.iter().cloned().map(Tag::Compound).collect(),
        },
    );
    base.insert(
        "TileEntities".to_string(),
        Tag::List {
            element_type: mc_core::nbt::TagType::Compound,
            items: tile_entities.iter().cloned().map(Tag::Compound).collect(),
        },
    );
    base
}

fn furnace_at(x: i32, y: i32, z: i32) -> StoredTileEntity {
    let mut f = FurnaceTileEntity::new();
    f.base.x = x;
    f.base.y = y;
    f.base.z = z;
    f.lit_time = 7;
    f.tick_count = 3;
    StoredTileEntity::Furnace(Box::new(f))
}

fn sign_at(x: i32, y: i32, z: i32, text: &str) -> StoredTileEntity {
    let mut s = SignTileEntity::new();
    s.base.x = x;
    s.base.y = y;
    s.base.z = z;
    s.messages[0] = text.to_string();
    StoredTileEntity::Sign(Box::new(s))
}

// ─────────────── entityBlocks 分段 ───────────────

#[test]
fn add_entity_buckets_by_y() {
    let mut c = ChunkEntities::new(0, 0);
    assert_eq!(c.add_entity(1, 0.5, 0.5, 0.5), 0, "y<16 → block 0");
    assert_eq!(c.add_entity(2, 0.5, 16.5, 0.5), 1);
    assert_eq!(c.add_entity(3, 0.5, 127.5, 0.5), 7);
    assert_eq!(c.add_entity(4, 0.5, 999.0, 0.5), 7, "超界钳到 7");
    assert_eq!(c.add_entity(5, 0.5, -5.0, 0.5), 0, "负 y 钳到 0");
    assert_eq!(c.count_entities(), 5);
}

#[test]
fn remove_entity_only_first_match() {
    let mut c = ChunkEntities::new(0, 0);
    c.add_entity(9, 0.0, 0.0, 0.0);
    c.add_entity(9, 0.0, 0.0, 0.0);
    assert!(c.remove_entity(9, 0));
    assert_eq!(
        c.count_entities(),
        1,
        "源 std::remove 移除所有匹配？——否：remove(first)"
    );
    assert!(!c.remove_entity(42, 0), "不存在 → false");
}

#[test]
fn get_entities_range_pads_two_blocks() {
    let mut c = ChunkEntities::new(0, 0);
    c.add_entity(1, 0.0, 0.5, 0.0); // block 0
    c.add_entity(2, 0.0, 17.5, 0.0); // block 1
    c.add_entity(3, 0.0, 40.5, 0.0); // block 2
                                     // bb.y0=18 → yc0 = floor(16/16) = 1；bb.y1=19 → yc1 = floor(21/16) = 1
    let got = c.get_entities_in_range(18.0, 19.0);
    assert_eq!(got, vec![2], "只命中 block 1");
    // 边界外扩 2 格：bb.y0=17.9 → yc0=0
    let got = c.get_entities_in_range(17.9, 19.0);
    assert_eq!(got, vec![1, 2]);
}

#[test]
fn get_entities_filters_by_aabb_and_except() {
    let mut c = ChunkEntities::new(0, 0);
    c.add_entity(1, 0.0, 0.0, 0.0);
    c.add_entity(2, 5.0, 0.0, 0.0);
    let bb = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    let aabb_of = |id: i32| -> Option<AABB> {
        match id {
            1 => Some(AABB::new(0.0, 0.0, 0.0, 1.0, 1.8, 1.0)),
            2 => Some(AABB::new(5.0, 0.0, 0.0, 6.0, 1.8, 1.0)),
            _ => None,
        }
    };
    assert_eq!(c.get_entities(None, &bb, &aabb_of), vec![1]);
    assert!(
        c.get_entities(Some(1), &bb, &aabb_of).is_empty(),
        "except 排除"
    );
}

// ─────────────── tileEntities ───────────────

#[test]
fn tile_entity_local_coordinates() {
    let mut c = ChunkEntities::new(2, 3); // 世界 x∈[32,48)、z∈[48,64)
    assert!(c.add_tile_entity(furnace_at(35, 64, 50)));
    assert!(c.has_tile_entity_at(35 - 32, 64, 50 - 48));
    assert!(!c.has_tile_entity_at(35, 64, 50), "键是局部坐标");
    // 重复位置 → false（源 setTileEntity 覆盖前由 addTileEntity 调用方判重）
    assert!(!c.add_tile_entity(furnace_at(35, 64, 50)));
    let te = c.remove_tile_entity(3, 64, 2).unwrap();
    assert_eq!(te.pos(), (35, 64, 50));
    assert!(c.tile_entities.is_empty());
}

#[test]
fn has_tile_entity_masks_absolute_position() {
    let mut c = ChunkEntities::new(1, 1);
    c.add_tile_entity(sign_at(17, 70, 17, "a"));
    // 源 :584 te->x & 15 / te->z & 15
    assert!(c.has_tile_entity(&sign_at(17, 70, 17, "b")));
    assert!(
        c.has_tile_entity(&sign_at(33, 70, 33, "c")),
        "同区块内等价位置（掩码后相同）"
    );
}

#[test]
fn tile_entity_should_save_filters_empty_containers() {
    let mut c = ChunkEntities::new(0, 0);
    // 空箱子 shouldSave=false；空熔炉 false；告示牌恒 true
    let mut chest = ChestTileEntity::new();
    chest.base.x = 1;
    c.add_tile_entity(StoredTileEntity::Chest(Box::new(chest)));
    c.add_tile_entity(sign_at(2, 64, 2, "hi"));
    let tags = c.tile_entity_tags();
    assert_eq!(tags.len(), 1, "只写 shouldSave 的（告示牌）");
    assert_eq!(tags[0]["id"], Tag::String("Sign".to_string()));
}

// ─────────────── TileEntity 静态加载 ───────────────

#[test]
fn load_static_dispatches_by_id_string() {
    let mut tag: BTreeMap<String, Tag> = BTreeMap::new();
    tag.insert("id".to_string(), Tag::String("NetherReactor".to_string()));
    tag.insert("x".to_string(), Tag::Int(10));
    tag.insert("y".to_string(), Tag::Int(64));
    tag.insert("z".to_string(), Tag::Int(20));
    tag.insert("IsInitialized".to_string(), Tag::Byte(1));
    tag.insert("Progress".to_string(), Tag::Short(1234));
    tag.insert("HasFinished".to_string(), Tag::Byte(1));
    let te = StoredTileEntity::load_static(&tag).unwrap();
    assert_eq!(te.type_id(), tile_entity_type::NETHER_REACTOR);
    match &te {
        StoredTileEntity::NetherReactor(r) => {
            assert!(r.is_initialized);
            assert!(r.has_finished);
            assert_eq!(r.progress, 1234);
            assert_eq!((r.base.x, r.base.y, r.base.z), (10, 64, 20));
        }
        _ => panic!("类型错误"),
    }
    // 未知 id → None
    let mut bad: BTreeMap<String, Tag> = BTreeMap::new();
    bad.insert("id".to_string(), Tag::String("MobSpawner".to_string()));
    assert!(StoredTileEntity::load_static(&bad).is_none());
    // 缺 id → None
    assert!(StoredTileEntity::load_static(&BTreeMap::new()).is_none());
}

#[test]
fn nether_reactor_load_skips_fields_when_not_initialized() {
    let mut tag: BTreeMap<String, Tag> = BTreeMap::new();
    tag.insert("id".to_string(), Tag::String("NetherReactor".to_string()));
    tag.insert("IsInitialized".to_string(), Tag::Byte(0));
    tag.insert("Progress".to_string(), Tag::Short(999));
    tag.insert("HasFinished".to_string(), Tag::Byte(1));
    let mut r = NetherReactorTileEntity::new();
    r.load(&tag);
    assert!(!r.is_initialized);
    assert_eq!(r.progress, 0, "未初始化时不读 Progress（源 :78）");
    assert!(!r.has_finished, "未初始化时不读 HasFinished");
}

// ─────────────── entities.dat 文件闭环 ───────────────

#[test]
fn entities_dat_file_header_and_roundtrip() {
    let dir = temp_dir("rt");
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(42);
    let zombie = spawn_zombie(&counter, &mut rng);
    let pig = spawn_pig(&counter, &mut rng);

    let entity_tags = encode_entity_tags(&[&zombie, &pig]);
    assert_eq!(entity_tags.len(), 2);

    let mut chunk = ChunkEntities::new(0, 0);
    chunk.add_tile_entity(furnace_at(1, 64, 1));
    chunk.add_tile_entity(sign_at(2, 64, 2, "hello"));
    let te_tags = chunk.tile_entity_tags();

    assert!(write_entities_dat(&dir, &entity_tags, &te_tags));

    // 文件头：ENT\0 + version + numBytes
    let bytes = std::fs::read(format!("{}/{}", dir, ENTITIES_DAT_NAME)).unwrap();
    assert_eq!(&bytes[0..4], &ENTITIES_HEADER);
    assert_eq!(
        i32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        ENTITIES_VERSION
    );
    let num = i32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    assert_eq!(bytes.len(), 12 + num, "numBytes 与实际 payload 一致");

    let (ents, tes) = read_entities_dat(&dir).unwrap();
    // 逐字节比较：源 ListTag 写出时按首元素重算类型（空列表恒 TAG_Byte，ListTag.h:27-33），
    // 故内存 Tag 的 element_type 与磁盘不同；以再编码字节为等价判据（PORT-CORE-003 已锁定）。
    assert_eq!(
        mc_core::nbt::encode("", &Tag::Compound(wrap_lists(&ents, &tes))),
        bytes[12..].to_vec(),
        "Entities/TileEntities 段字节等价"
    );
    assert_eq!(ents.len(), entity_tags.len());
    assert_eq!(tes.len(), te_tags.len());
    for (a, b) in ents.iter().zip(entity_tags.iter()) {
        assert_eq!(a, b, "实体标签逐字段等价");
    }
    // 内存 Tag 的 List.element_type 在源写盘时按首元素重算（空列表 → TAG_Byte），
    // 故这里只比较“再编码后”的字节等价（已在上方断言）。

    // 往返后的实体可重建
    assert_eq!(
        ents[0].get("id"),
        Some(&Tag::Int(mob_types::ZOMBIE)),
        "实体 id 写入 entityType"
    );
    assert_eq!(ents[1].get("id"), Some(&Tag::Int(mob_types::PIG)));
}

#[test]
fn entities_dat_missing_file_returns_none() {
    let dir = temp_dir("missing");
    assert!(read_entities_dat(&dir).is_none());
}

#[test]
fn entities_dat_rejects_oversized_num_bytes() {
    let dir = temp_dir("oversize");
    let mut f = std::fs::File::create(format!("{}/{}", dir, ENTITIES_DAT_NAME)).unwrap();
    use std::io::Write;
    f.write_all(&ENTITIES_HEADER).unwrap();
    f.write_all(&1i32.to_le_bytes()).unwrap();
    f.write_all(&9999i32.to_le_bytes()).unwrap(); // 声称 9999 字节但文件无 payload
    f.write_all(&[0u8; 4]).unwrap();
    drop(f);
    assert!(
        read_entities_dat(&dir).is_none(),
        "numBytes > left 时拒绝（源 :530）"
    );
}

#[test]
fn entity_lists_encode_lists_as_compound() {
    let mut e: BTreeMap<String, Tag> = BTreeMap::new();
    e.insert("id".to_string(), Tag::Int(32));
    let payload = encode_entity_lists(&[e.clone()], &[]);
    let (_, Tag::Compound(base)) = mc_core::nbt::decode(&payload).unwrap() else {
        panic!("根应为 Compound");
    };
    assert!(matches!(base.get("Entities"), Some(Tag::List { .. })));
    // 空列表源写 TAG_Byte 类型 + size 0（ListTag.h:27-33）
    match base.get("TileEntities") {
        Some(Tag::List { items, .. }) => assert!(items.is_empty()),
        _ => panic!("TileEntities 应为空 List"),
    }
}

#[test]
fn entity_save_skips_removed_and_typeless() {
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(1);
    let mut zombie = spawn_zombie(&counter, &mut rng);
    let mut typeless = spawn_pig(&counter, &mut rng);
    typeless.entity.entity_type = 0; // 源 getEntityTypeId()==0 → save false
    zombie.entity.remove();
    assert!(encode_entity_tags(&[&zombie, &typeless]).is_empty());
}

#[test]
fn entity_id_classification_matches_factory() {
    assert_eq!(classify_entity_id(-1), EntityIdKind::Negative);
    assert_eq!(classify_entity_id(0), EntityIdKind::Mob);
    assert_eq!(classify_entity_id(63), EntityIdKind::Mob);
    assert_eq!(classify_entity_id(64), EntityIdKind::Object);
    assert_eq!(classify_entity_id(83), EntityIdKind::Object);
    // MobFactory 覆盖的类型（MobFactory.h:14-48）
    for t in [
        mob_types::CHICKEN,
        mob_types::COW,
        mob_types::PIG,
        mob_types::SHEEP,
        mob_types::CREEPER,
        mob_types::ZOMBIE,
        mob_types::SKELETON,
        mob_types::SPIDER,
        mob_types::PIG_ZOMBIE,
    ] {
        assert!(mob_type_supported(t), "mob {t} 应可创建");
    }
    assert!(!mob_type_supported(1), "BaseEnemy 不是可创建 mob");
    // EntityFactory 覆盖的对象类型（EntityFactory.cpp:12-24）
    for t in [64, 65, 66, 80, 81, 82, 83] {
        assert!(object_type_supported(t));
    }
    assert!(!object_type_supported(70));
}

// ─────────────── 变异测试 ───────────────

#[test]
fn mutation_entity_bucket_clamp_is_eight_blocks() {
    // 若上限写成 16 或不做钳制，y=200 会越界 panic；源钳到 7
    let mut c = ChunkEntities::new(0, 0);
    assert_eq!(c.add_entity(1, 0.0, 200.0, 0.0), 7);
    assert_eq!(c.entity_blocks.len(), 8);
}

#[test]
fn mutation_tile_entity_key_is_local_not_absolute() {
    // 用绝对坐标做键会让同区块 (17,70,17) 与 (1,70,1) 冲突判定失效
    let mut c = ChunkEntities::new(1, 1);
    c.add_tile_entity(sign_at(17, 70, 17, "x"));
    assert!(c.has_tile_entity_at(1, 70, 1));
    assert!(!c.has_tile_entity_at(17, 70, 17));
}

#[test]
fn mutation_get_entities_pad_is_two() {
    // 若 pad 写成 0，bb.y0=17.9 的 yc0 会是 1 而不是 0，漏掉 block 0 的实体
    let mut c = ChunkEntities::new(0, 0);
    c.add_entity(1, 0.0, 0.5, 0.0);
    assert_eq!(c.get_entities_in_range(17.9, 19.0), vec![1]);
}

#[test]
fn mutation_should_save_respected_in_serialization() {
    // 去掉 shouldSave 过滤会让空箱子被写出（源 ChestTileEntity::shouldSave 只写非空）
    let mut c = ChunkEntities::new(0, 0);
    let mut chest = ChestTileEntity::new();
    chest.base.x = 1;
    c.add_tile_entity(StoredTileEntity::Chest(Box::new(chest)));
    assert!(c.tile_entity_tags().is_empty());
}
