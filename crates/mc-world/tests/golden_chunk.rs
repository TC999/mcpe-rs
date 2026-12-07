//! DataLayer / 区块序列化 golden 对拍（PORT-WORLD-001，L0）。
//!
//! `tests/golden/chunk/cases.json` 由 C++ 参考实现（源 `DataLayer.h` +
//! `LevelChunk.cpp:630-665` 的同一算法）生成，本测试逐项比对。

use mc_world::chunk::ChunkData;
use mc_world::data_layer::{DataLayer, CHUNK_WIDTH, LEVEL_HEIGHT};
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_golden(relative: &str) -> String {
    let path = workspace_root().join("tests/golden").join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()))
}

/// 从 JSON 中取 `"key": <整数>` 的值。
fn int_field(json: &str, key: &str) -> i64 {
    let needle = format!("\"{key}\": ");
    for line in json.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix(&needle) {
            let v: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '-')
                .collect();
            return v.parse().unwrap_or_else(|_| panic!("field {key}: {rest}"));
        }
    }
    panic!("golden 中找不到字段 {key}")
}

fn str_field(json: &str, key: &str) -> String {
    let needle = format!("\"{key}\": \"");
    for line in json.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix(&needle) {
            let v: String = rest.chars().take_while(|c| *c != '"').collect();
            return v;
        }
    }
    panic!("golden 中找不到字段 {key}")
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[test]
fn data_layer_scalars_match_cpp() {
    let json = read_golden("chunk/cases.json");

    // 构造长度
    let d = DataLayer::new(32768);
    assert_eq!(d.length as i64, int_field(&json, "ctor_length"));
    assert_eq!(d.slot_max as i64, int_field(&json, "ctor_slotMax"));

    // 4-bit 打包：偶数 pos 低位、奇数 pos 高位
    let mut p = DataLayer::new(32768);
    p.set(0, 5);
    p.set(1, 10);
    assert_eq!(p.data[0] as i64, int_field(&json, "pack_byte"));
    assert_eq!(p.get(0) as i64, int_field(&json, "pack_get0"));
    assert_eq!(p.get(1) as i64, int_field(&json, "pack_get1"));

    // 截断到低 4 位
    let mut t = DataLayer::new(32768);
    t.set(0, 0xff);
    assert_eq!(t.data[0] as i64, int_field(&json, "truncate_byte"));

    // 3D 索引：x<<11 | z<<7 | y（z 在中间！）
    let mut i3 = DataLayer::new(32768);
    i3.set_at(1, 2, 3, 7);
    assert_eq!(i3.get_at(1, 2, 3) as i64, int_field(&json, "idx_get"));
    assert_eq!(i3.get(2434), 7, "扁平索引应为 2434");

    // setAll 缺陷：任何输入都清零
    let mut sa = DataLayer::new(32768);
    sa.set_all(15);
    assert_eq!(sa.data[0] as i64, int_field(&json, "setall15_byte"));
    assert_eq!(sa.data[0], 0, "源缺陷：setAll(15) 也是清零");
}

#[test]
fn chunk_serialization_matches_cpp_hash() {
    let json = read_golden("chunk/cases.json");

    // 用与生成器完全相同的确定性图案构造区块
    let mut c = ChunkData::new();
    for i in 0..c.blocks.len() {
        c.blocks[i] = (i % 251) as u8;
    }
    for i in 0..c.data.data.len() {
        c.data.data[i] = (i % 251) as u8;
        c.block_light.data[i] = ((i * 3) % 251) as u8;
        c.sky_light.data[i] = ((i * 7) % 251) as u8;
    }

    let mut buf = vec![0u8; ChunkData::serialized_len()];
    let end = c.get_blocks_and_data(&mut buf, 0, 0, 0, CHUNK_WIDTH, LEVEL_HEIGHT, 16, 0);

    // 长度
    assert_eq!(end as i64, int_field(&json, "len"));

    // 整体哈希：段顺序、布局、索引全部一致才可能相同
    let expected_hash = str_field(&json, "fnv1a64");
    let actual_hash = format!("{:016x}", fnv1a64(&buf));
    assert_eq!(
        actual_hash, expected_hash,
        "区块序列化字节流与 C++ 参考实现不一致（段顺序/布局/索引有差异）"
    );
}

#[test]
fn chunk_sample_bytes_match_cpp() {
    let json = read_golden("chunk/cases.json");

    let mut c = ChunkData::new();
    for i in 0..c.blocks.len() {
        c.blocks[i] = (i % 251) as u8;
    }
    for i in 0..c.data.data.len() {
        c.data.data[i] = (i % 251) as u8;
        c.block_light.data[i] = ((i * 3) % 251) as u8;
        c.sky_light.data[i] = ((i * 7) % 251) as u8;
    }
    let mut buf = vec![0u8; ChunkData::serialized_len()];
    c.get_blocks_and_data(&mut buf, 0, 0, 0, CHUNK_WIDTH, LEVEL_HEIGHT, 16, 0);

    // 解析 samples 数组：[{"at":0,"v":0},...]
    let mut checked = 0;
    for chunk in json.split("{\"at\":").skip(1) {
        let (at_s, rest) = chunk.split_once(",\"v\":").expect("at/v split");
        let v_s: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        let at: usize = at_s.trim().parse().expect("at");
        let v: u8 = v_s.parse().expect("v");
        assert_eq!(buf[at], v, "偏移 {at} 处的字节不符");
        checked += 1;
    }
    assert_eq!(checked, 9, "samples 数量应为 9");
}

#[test]
fn round_trip_restores_all_four_segments() {
    let mut c = ChunkData::new();
    for i in 0..c.blocks.len() {
        c.blocks[i] = ((i * 13) % 251) as u8;
    }
    for i in 0..c.data.data.len() {
        c.data.data[i] = ((i * 17) % 251) as u8;
        c.block_light.data[i] = ((i * 19) % 251) as u8;
        c.sky_light.data[i] = ((i * 23) % 251) as u8;
    }

    let mut buf = vec![0u8; ChunkData::serialized_len()];
    let end = c.get_blocks_and_data(&mut buf, 0, 0, 0, CHUNK_WIDTH, LEVEL_HEIGHT, 16, 0);

    let mut back = ChunkData::new();
    let end2 = back.set_blocks_and_data(&buf, 0, 0, 0, CHUNK_WIDTH, LEVEL_HEIGHT, 16, 0);
    assert_eq!(end, end2, "get/set 返回的偏移必须一致");
    assert_eq!(back, c, "round-trip 后四段数组必须完全一致");
}
