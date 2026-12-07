//! prepareHeights 方块填充 golden 对拍（PORT-WORLD-005，L1）。
//!
//! `tests/golden/prepare_heights/cases.json` 由 C++ 侧复刻的 prepareHeights 生成。
//! 每个区块使用**自己的** 16×16 温湿度数组（与源 `getBiomeBlock(xOffs*16, zOffs*16, 16, 16)` 一致）。

use mc_core::random::Random;
use mc_world::level_source::TerrainGenerator;
use mc_world::synth::PerlinNoise;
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

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// 为指定区块计算 16×16 温湿度（与源 `getBiomeBlock(xo, zo, 16, 16)` 等价）。
fn chunk_temps(seed: i64, cx: i32, cz: i32) -> (Vec<f32>, Vec<f32>) {
    let mut rt = Random::new(seed.wrapping_mul(9871));
    let mut rd = Random::new(seed.wrapping_mul(39811));
    let mut rn = Random::new(seed.wrapping_mul(543321));
    let t_map = PerlinNoise::new(&mut rt, 4);
    let d_map = PerlinNoise::new(&mut rd, 4);
    let n_map = PerlinNoise::new(&mut rn, 2);

    let xo = cx * 16;
    let zo = cz * 16;
    let mut temps = vec![0.0f32; 256];
    let mut downs = vec![0.0f32; 256];
    let mut noises = vec![0.0f32; 256];
    t_map.get_region_2d_scaled(&mut temps, xo, zo, 16, 16, 2.0 / 80.0, 2.0 / 80.0, 0.25);
    d_map.get_region_2d_scaled(&mut downs, xo, zo, 16, 16, 2.0 / 40.0, 2.0 / 40.0, 0.3333);
    n_map.get_region_2d_scaled(&mut noises, xo, zo, 16, 16, 0.25, 0.25, 0.588);

    for i in 0..256 {
        let noise = noises[i] * 1.1 + 0.5;
        let mut split2 = 0.01f32;
        let mut split1 = 1.0 - split2;
        let mut t = (temps[i] * 0.15 + 0.7) * split1 + noise * split2;
        split2 = 0.002;
        split1 = 1.0 - split2;
        let mut d = (downs[i] * 0.15 + 0.5) * split1 + noise * split2;
        t = 1.0 - ((1.0 - t) * (1.0 - t));
        if t < 0.0 {
            t = 0.0;
        }
        if d < 0.0 {
            d = 0.0;
        }
        if t > 1.0 {
            t = 1.0;
        }
        if d > 1.0 {
            d = 1.0;
        }
        temps[i] = t;
        downs[i] = d;
    }
    (temps, downs)
}

#[derive(Debug)]
struct GoldenChunk {
    cx: i32,
    cz: i32,
    blocks_fn: String,
    air: i64,
    ice: i64,
    rock: i64,
    water: i64,
}

fn parse_chunks(json: &str) -> Vec<GoldenChunk> {
    let mut out = Vec::new();
    for line in json.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("{\"air\": ") else {
            continue;
        };
        // 形如：16384, "blocks_fn": "b5c2...", "cx": 0, "cz": 0, "ice": 0, ...
        // 先按 `", "` 切成若干 "key": value 片段，再各自 split_once(": ")。
        let mut fields = std::collections::HashMap::new();
        let first = rest.split_once(", ").expect("air 后的分隔符");
        fields.insert("air".to_string(), first.0.trim().to_string());
        for part in first.1.split(", ") {
            // 最后一段可能是 `"water": 817}` 或 `"water": 817},`（尾逗号），两者都要剥掉
            let part = part.trim_end_matches([',', '}'].as_ref());
            if let Some((k, v)) = part.split_once(": ") {
                fields.insert(
                    k.trim().trim_matches('"').to_string(),
                    v.trim().trim_matches('"').to_string(),
                );
            }
        }
        out.push(GoldenChunk {
            air: fields["air"].parse().expect("air"),
            blocks_fn: fields["blocks_fn"].clone(),
            cx: fields["cx"].parse().expect("cx"),
            cz: fields["cz"].parse().expect("cz"),
            ice: fields["ice"].parse().expect("ice"),
            rock: fields["rock"].parse().expect("rock"),
            water: fields["water"].parse().expect("water"),
        });
    }
    out
}

#[test]
fn prepare_heights_matches_cpp_bit_for_bit() {
    let json = read_golden("prepare_heights/cases.json");
    let chunks = parse_chunks(&json);
    assert_eq!(chunks.len(), 10, "golden 区块数量");

    let seed = 987_654_321i64;
    let gen = TerrainGenerator::new(seed);

    for c in &chunks {
        let (temps, downs) = chunk_temps(12345, c.cx, c.cz);
        let buffer = gen.get_heights(c.cx * 16, 0, c.cz * 16, 2, 17, 2, &temps, &downs);

        let mut blocks = vec![0u8; 32768];
        gen.prepare_heights(&mut blocks, &buffer, &temps);

        let actual_fn = format!("{:016x}", fnv1a64(&blocks));
        assert_eq!(
            actual_fn, c.blocks_fn,
            "区块 ({}, {}) 的方块数组哈希不一致",
            c.cx, c.cz
        );

        let mut air = 0i64;
        let mut rock = 0i64;
        let mut water = 0i64;
        let mut ice = 0i64;
        for &b in &blocks {
            match b {
                0 => air += 1,
                1 => rock += 1,
                9 => water += 1,
                79 => ice += 1,
                _ => panic!("意外的方块 ID {b}（区块 {},{ }）", c.cx, c.cz),
            }
        }
        assert_eq!(air, c.air, "区块 ({},{}) air 计数", c.cx, c.cz);
        assert_eq!(rock, c.rock, "区块 ({},{}) rock 计数", c.cx, c.cz);
        assert_eq!(water, c.water, "区块 ({},{}) water 计数", c.cx, c.cz);
        assert_eq!(ice, c.ice, "区块 ({},{}) ice 计数", c.cx, c.cz);
    }
}

#[test]
fn golden_covers_all_four_block_types() {
    let json = read_golden("prepare_heights/cases.json");
    let chunks = parse_chunks(&json);

    let has_air = chunks.iter().any(|c| c.air > 0);
    let has_rock = chunks.iter().any(|c| c.rock > 0);
    let has_water = chunks.iter().any(|c| c.water > 0);
    let has_ice = chunks.iter().any(|c| c.ice > 0);

    assert!(has_air, "golden 未覆盖 air");
    assert!(has_rock, "golden 未覆盖 rock");
    assert!(has_water, "golden 未覆盖 water");
    assert!(has_ice, "golden 未覆盖 ice（冰分支无法验证）");
}
