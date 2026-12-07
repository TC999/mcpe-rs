//! LakeFeature golden 对拍（PORT-WORLD-013，L1）。
//!
//! `tests/golden/lake/cases.json` 由 C++ 侧逐行复刻生成。
//! 每例比对：返回值 / 世界 FNV 哈希 / 液体数 / 草数 / 岩石数 / 种草数 / 加固数 / 随机消耗。

use mc_core::random::Random;
use mc_world::feature::{BlockWorld, LakeFeature};
use mc_world::material::{materials, Material};
use std::path::PathBuf;

const MIN_X: i32 = -48;
const MAX_X: i32 = 48;
const MIN_Z: i32 = -48;
const MAX_Z: i32 = 48;
const W: usize = (MAX_X - MIN_X + 1) as usize;
const D: usize = (MAX_Z - MIN_Z + 1) as usize;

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

/// 与 C++ 侧 `FeatureWorld` 完全相同的布局（-48..48 × 0..127 × -48..48）。
struct FeatureWorld {
    blocks: Vec<u8>,
}

impl FeatureWorld {
    fn new() -> Self {
        FeatureWorld {
            blocks: vec![0u8; W * 128 * D],
        }
    }

    fn idx(x: i32, y: i32, z: i32) -> usize {
        (((x - MIN_X) as usize) * 128 + (y as usize)) * D + (z - MIN_Z) as usize
    }

    fn in_range(x: i32, z: i32) -> bool {
        (MIN_X..=MAX_X).contains(&x) && (MIN_Z..=MAX_Z).contains(&z)
    }

    #[allow(clippy::too_many_arguments)]
    fn fill(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, z0: i32, z1: i32, v: u8) {
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    if Self::in_range(x, z) && (0..128).contains(&y) {
                        self.blocks[Self::idx(x, y, z)] = v;
                    }
                }
            }
        }
    }
}

impl BlockWorld for FeatureWorld {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) || !Self::in_range(x, z) {
            return 0;
        }
        self.blocks[Self::idx(x, y, z)]
    }

    fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool {
        if !(0..128).contains(&y) || !Self::in_range(x, z) {
            return false;
        }
        self.blocks[Self::idx(x, y, z)] = tile;
        true
    }

    /// 与 C++ 复刻侧同一材质模型：0=air，8/9/10/11=液体，其余=石头。
    fn get_material(&self, x: i32, y: i32, z: i32) -> Material {
        match self.get_tile(x, y, z) {
            0 => materials::AIR,
            8 | 9 => materials::WATER,
            10 | 11 => materials::LAVA,
            _ => materials::STONE,
        }
    }

    fn get_raw_brightness(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        0
    }

    /// 与 C++ 复刻侧 `lakeCanSeeSky` 完全一致：正上方全是空气即可见天空。
    fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool {
        ((y + 1)..128).all(|yy| self.get_tile(x, yy, z) == 0)
    }
}

#[derive(Debug)]
struct Case {
    scene: String,
    seed: i64,
    tile: u8,
    x: i32,
    y: i32,
    z: i32,
    ret: i32,
    placed: i64,
    grass: i64,
    grass_placed: i64,
    rock: i64,
    rock_placed: i64,
    blocks_fn: String,
    after_random: i64,
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": ");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {line}"))
        + pat.len();
    let rest = &line[start..];
    let end = rest
        .find([',', '}'])
        .unwrap_or_else(|| panic!("字段 {key} 无终止符: {line}"));
    rest[..end].trim().trim_matches('"')
}

fn parse_i64(line: &str, key: &str) -> i64 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

fn parse_cases(json: &str) -> Vec<Case> {
    let mut out = Vec::new();
    for line in json.lines() {
        let t = line.trim().trim_end_matches(',');
        if !t.starts_with("{\"afterRandom\": ") {
            continue;
        }
        out.push(Case {
            scene: field(t, "scene").to_string(),
            seed: parse_i64(t, "seed"),
            tile: parse_i64(t, "tile") as u8,
            x: parse_i64(t, "x") as i32,
            y: parse_i64(t, "y") as i32,
            z: parse_i64(t, "z") as i32,
            ret: parse_i64(t, "ret") as i32,
            placed: parse_i64(t, "placed"),
            grass: parse_i64(t, "grass"),
            grass_placed: parse_i64(t, "grass_placed"),
            rock: parse_i64(t, "rock"),
            rock_placed: parse_i64(t, "rock_placed"),
            blocks_fn: field(t, "blocks_fn").to_string(),
            after_random: parse_i64(t, "afterRandom"),
        });
    }
    out
}

fn build_scene(c: &Case) -> FeatureWorld {
    let mut world = FeatureWorld::new();
    let (cx, cy, cz) = (c.x, c.y, c.z);
    match c.scene.as_str() {
        "rock_solid" | "lava_solid" => {
            world.fill(-48, 48, 0, 127, -48, 48, 1);
        }
        "surface" | "water_surface" | "lava_surface" => {
            world.fill(-48, 48, 0, 59, -48, 48, 1);
            world.fill(-48, 48, 60, 60, -48, 48, 2);
        }
        "dirt_top" => {
            world.fill(-48, 48, 0, 62, -48, 48, 1);
            world.fill(-48, 48, 63, 64, -48, 48, 3);
        }
        "dirt_buried" => {
            world.fill(-48, 48, 0, 38, -48, 48, 1);
            world.fill(-48, 48, 39, 42, -48, 48, 3);
            world.fill(-48, 48, 43, 127, -48, 48, 1);
        }
        "liquid_block" => {
            world.fill(-48, 48, 0, cy, -48, 48, 1);
            world.fill(cx - 1, cx + 16, cy, cy + 3, cz - 1, cz + 16, 8);
        }
        "air_block" => {
            world.fill(-48, 48, 0, cy, -48, 48, 1);
            world.fill(cx - 1, cx + 16, cy - 4, cy - 1, cz - 1, cz + 16, 0);
        }
        "same_tile" => {
            world.fill(-48, 48, 0, cy, -48, 48, 1);
            world.fill(cx - 1, cx + 16, cy - 4, cy - 1, cz - 1, cz + 16, 8);
        }
        other => panic!("未知 scene: {other}"),
    }
    world
}

#[test]
fn golden_lake_matches_cpp() {
    let json = read_golden("lake/cases.json");
    let cases = parse_cases(&json);
    assert!(!cases.is_empty(), "golden 用例为空");

    for c in &cases {
        let mut world = build_scene(c);
        let mut random = Random::new(c.seed);
        let feat = LakeFeature::new(c.tile);

        // 源 place 会把 x/z 各减 8，这里直接传原值（与 C++ 复刻一致）
        let ret = feat.place(&mut world, &mut random, c.x, c.y, c.z);

        assert_eq!(i32::from(ret), c.ret, "scene {} 的返回值", c.scene);

        let count = |v: u8| world.blocks.iter().filter(|&&b| b == v).count() as i64;
        assert_eq!(count(c.tile), c.placed, "scene {} 的液体数", c.scene);
        assert_eq!(count(2), c.grass, "scene {} 的草数", c.scene);
        assert_eq!(count(1), c.rock, "scene {} 的岩石数", c.scene);

        let h = format!("{:016x}", fnv1a64(&world.blocks));
        assert_eq!(h, c.blocks_fn, "scene {} 的世界哈希", c.scene);

        let after = i64::from(random.next_int());
        assert_eq!(after, c.after_random, "scene {} 的随机消耗", c.scene);
    }
}

/// 分支覆盖自检：golden 必须同时覆盖「种草」「岩浆加固」「提前 false」三条路径。
#[test]
fn golden_lake_covers_all_branches() {
    let json = read_golden("lake/cases.json");
    let cases = parse_cases(&json);

    assert!(cases.iter().any(|c| c.ret == 1), "应覆盖成功路径");
    assert!(cases.iter().any(|c| c.ret == 0), "应覆盖提前 false 路径");
    assert!(cases.iter().any(|c| c.grass_placed > 0), "应覆盖种草分支");
    assert!(
        cases.iter().any(|c| c.rock_placed > 0),
        "应覆盖岩浆加固分支"
    );
    assert!(
        cases.iter().any(|c| c.tile == 8 && c.ret == 1),
        "应覆盖水湖成功"
    );
    assert!(
        cases.iter().any(|c| c.tile == 10 && c.ret == 1),
        "应覆盖岩浆湖成功"
    );
    assert!(
        cases.iter().any(|c| c.placed == 0),
        "应覆盖「未放置任何液体」"
    );
}
