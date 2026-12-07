//! buildSurfaces golden 对拍（PORT-WORLD-006，L1）。
//!
//! `tests/golden/surfaces/cases.json` 由 C++ 侧复刻的 buildSurfaces 生成。
//! 注意：源中 `temp = 1` 硬编码，故 ice 分支永不触发（本测试同样不会出现 ice）。

use mc_core::random::Random;
use mc_world::biome::{classify, BiomeKind};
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

fn chunk_temps_and_biomes(seed: i64, cx: i32, cz: i32) -> (Vec<f32>, Vec<f32>, Vec<BiomeKind>) {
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

    let biomes: Vec<BiomeKind> = (0..256).map(|i| classify(temps[i], downs[i])).collect();
    (temps, downs, biomes)
}

#[derive(Debug)]
struct Row {
    cx: i32,
    cz: i32,
    blocks_fn: String,
    counts: std::collections::HashMap<String, i64>,
}

fn parse_rows(json: &str) -> Vec<Row> {
    let mut out = Vec::new();
    for line in json.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("{\"air\": ") else {
            continue;
        };
        let mut counts = std::collections::HashMap::new();
        let mut blocks_fn = String::new();
        let mut cx = 0i32;
        let mut cz = 0i32;
        let first = rest.split_once(", ").expect("air split");
        counts.insert("air".to_string(), first.0.trim().parse().expect("air"));
        for part in first.1.split(", ") {
            let part = part.trim_end_matches([',', '}'].as_ref());
            if let Some((k, v)) = part.split_once(": ") {
                let key = k.trim().trim_matches('"').to_string();
                let val = v.trim().trim_matches('"').to_string();
                match key.as_str() {
                    "blocks_fn" => blocks_fn = val,
                    "cx" => cx = val.parse().expect("cx"),
                    "cz" => cz = val.parse().expect("cz"),
                    _ => {
                        counts.insert(key, val.parse().expect("count"));
                    }
                }
            }
        }
        out.push(Row {
            cx,
            cz,
            blocks_fn,
            counts,
        });
    }
    out
}

#[test]
fn build_surfaces_matches_cpp_byte_for_byte() {
    let json = read_golden("surfaces/cases.json");
    let rows = parse_rows(&json);
    assert_eq!(rows.len(), 10, "golden 区块数量");

    let seed = 987_654_321i64;
    let mut gen = TerrainGenerator::new(seed);

    for row in &rows {
        let (temps, downs, biomes) = chunk_temps_and_biomes(12345, row.cx, row.cz);
        let buffer = gen.get_heights(row.cx * 16, 0, row.cz * 16, 2, 17, 2, &temps, &downs);
        let mut blocks = vec![0u8; 32768];
        gen.prepare_heights(&mut blocks, &buffer, &temps);

        // 源 getChunk：random.setSeed(xOffs*341872712 + zOffs*132899541)
        let surf_seed = i64::from(row.cx) * 341_872_712 + i64::from(row.cz) * 132_899_541;
        gen.set_random_seed(surf_seed);
        gen.build_surfaces(row.cx, row.cz, &mut blocks, &biomes);

        let actual = format!("{:016x}", fnv1a64(&blocks));
        assert_eq!(
            actual, row.blocks_fn,
            "区块 ({},{}) 方块数组哈希不一致",
            row.cx, row.cz
        );

        let mut got = std::collections::HashMap::new();
        for &b in &blocks {
            *got.entry(b).or_insert(0i64) += 1;
        }
        let name = |id: u8| match id {
            0 => "air",
            1 => "rock",
            2 => "grass",
            7 => "bedrock",
            9 => "water",
            12 => "sand",
            13 => "gravel",
            24 => "sandstone",
            other => panic!("意外方块 ID {other}"),
        };
        for (id, key) in [
            (0u8, "air"),
            (1, "rock"),
            (2, "grass"),
            (7, "bedrock"),
            (9, "water"),
            (12, "sand"),
            (13, "gravel"),
            (24, "sandstone"),
        ] {
            let actual_count = *got.get(&id).unwrap_or(&0);
            let expected = *row.counts.get(key).unwrap_or(&0);
            assert_eq!(
                actual_count,
                expected,
                "区块 ({},{}) {} 计数不一致（{}）",
                row.cx,
                row.cz,
                key,
                name(id)
            );
        }
    }
}

#[test]
fn surfaces_never_produce_ice_due_to_hardcoded_temp() {
    // 源 buildSurfaces 中 `float temp = 1;` 硬编码 → `temp < 0.15` 恒 false → ice 永不出现在地表
    // 这是原版缺陷（@todo 未完成），本测试锁定该行为，防止有人「顺手修好」破坏对拍。
    let json = read_golden("surfaces/cases.json");
    for line in json.lines() {
        assert!(
            !line.contains("\"ice\""),
            "golden 中不应出现 ice 字段（源硬编码 temp=1，冰分支是死代码）"
        );
    }
    // 正例：prepareHeights 阶段确实会产生 ice（在 waterHeight-1 层）
    // 但 buildSurfaces 会把表层覆盖成 water（因 temp=1 > 0.15）
    let (temps, downs, _) = chunk_temps_and_biomes(12345, 20, -20);
    let gen = TerrainGenerator::new(987_654_321);
    let buffer = gen.get_heights(20 * 16, 0, -20 * 16, 2, 17, 2, &temps, &downs);
    let mut blocks = vec![0u8; 32768];
    gen.prepare_heights(&mut blocks, &buffer, &temps);
    let ice_before = blocks.iter().filter(|&&b| b == 79).count();
    assert!(ice_before > 0, "prepareHeights 阶段应产生冰（用于对照）");
}
