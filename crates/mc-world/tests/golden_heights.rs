//! 地形高度场 golden 对拍（PORT-WORLD-004，L1 容差 0）。
//!
//! `tests/golden/heights/cases.json` 由 C++ 侧复刻的 getHeights 生成，
//! 其中噪声部分是**真实的源实现**（PerlinNoise 直接编译）。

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

fn f32_from_hex(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s.trim(), 16).expect("hex f32 bits"))
}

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

/// 与 C++ 生成器相同的方式构造温度/湿度数组（seed 12345）。
fn build_temps_downfalls() -> (Vec<f32>, Vec<f32>) {
    let mut rt = Random::new(12345i64.wrapping_mul(9871));
    let mut rd = Random::new(12345i64.wrapping_mul(39811));
    let mut rn = Random::new(12345i64.wrapping_mul(543321));
    let t_map = PerlinNoise::new(&mut rt, 4);
    let d_map = PerlinNoise::new(&mut rd, 4);
    let n_map = PerlinNoise::new(&mut rn, 2);

    let mut temps = vec![0.0f32; 256];
    let mut downs = vec![0.0f32; 256];
    let mut noises = vec![0.0f32; 256];
    t_map.get_region_2d_scaled(&mut temps, 0, 0, 16, 16, 2.0 / 80.0, 2.0 / 80.0, 0.25);
    d_map.get_region_2d_scaled(&mut downs, 0, 0, 16, 16, 2.0 / 40.0, 2.0 / 40.0, 0.3333);
    n_map.get_region_2d_scaled(&mut noises, 0, 0, 16, 16, 0.25, 0.25, 0.588);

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

#[test]
fn noise_hashes_match_cpp() {
    let json = read_golden("heights/cases.json");
    let gen = TerrainGenerator::new(987_654_321);
    let hashes = gen.noise_hashes();

    // 顺序与 TerrainGenerator::noise_hashes 一致：
    // lperlin1, lperlin2, perlin1, perlin2, perlin3, scale, depth, forest
    let keys = [
        "lperlin1", "lperlin2", "perlin1", "perlin2", "perlin3", "scale", "depth", "forest",
    ];
    for (i, k) in keys.iter().enumerate() {
        assert_eq!(
            i64::from(hashes[i]),
            int_field(&json, k),
            "噪声 {k} 的 hashCode 与 C++ 不一致（构造顺序或层数错误）"
        );
    }
}

#[test]
fn heights_match_cpp_bit_for_bit() {
    let json = read_golden("heights/cases.json");
    let (temps, downs) = build_temps_downfalls();
    let gen = TerrainGenerator::new(987_654_321);

    let chunk_cases: [(i32, i32); 6] = [(0, 0), (1, 0), (0, 1), (-1, -1), (5, 7), (-13, 22)];

    for (cx, cz) in chunk_cases {
        let actual = gen.get_heights(cx, 0, cz, 2, 17, 2, &temps, &downs);
        assert_eq!(actual.len(), 2 * 17 * 2, "高度场长度");

        // 从 golden 中定位该区块的 values 段
        let marker = format!("{{\"cx\": {cx}, \"cz\": {cz}, \"values\": [");
        let start = json
            .find(&marker)
            .unwrap_or_else(|| panic!("golden 中找不到区块 ({cx},{cz})"));
        let body = &json[start + marker.len()..];

        let mut expected = Vec::new();
        for line in body.lines() {
            let t = line.trim();
            if t.starts_with(']') {
                break;
            }
            let v = t.trim_end_matches(',').trim_matches('"');
            if !v.is_empty() && v.chars().all(|c| c.is_ascii_hexdigit()) {
                expected.push(f32_from_hex(v));
            }
        }

        assert_eq!(
            expected.len(),
            actual.len(),
            "区块 ({cx},{cz}) 的 golden 值数量不符"
        );
        for (i, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
            assert_eq!(
                a.to_bits(),
                e.to_bits(),
                "区块 ({cx},{cz}) 第 {i} 个高度值不一致：rust={a}, cpp={e}"
            );
        }
    }
}
