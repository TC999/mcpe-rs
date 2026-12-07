//! Clay / Cactus / Flower golden 对拍（PORT-WORLD-009，L1）。
//!
//! `tests/golden/simple_features/cases.json` 由 C++ 侧复刻生成。
//! 每例比对：世界 FNV 哈希 + 放置数 + 消耗后 random 状态。

use mc_core::mth;
use mc_core::random::Random;
use mc_world::feature::{BlockWorld, CactusFeature, ClayFeature, FlowerFeature};
use mc_world::material::{materials, Material};
use std::path::PathBuf;

const MIN_X: i32 = -48;
const MAX_X: i32 = 48;
const MIN_Z: i32 = -48;
const MAX_Z: i32 = 48;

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

/// 与 C++ 侧 `FeatureWorld` 完全相同的布局。
struct FeatureWorld {
    blocks: Vec<u8>,
}

impl FeatureWorld {
    fn new() -> Self {
        let w = (MAX_X - MIN_X + 1) as usize;
        let d = (MAX_Z - MIN_Z + 1) as usize;
        FeatureWorld {
            blocks: vec![0u8; w * 128 * d],
        }
    }

    fn idx(&self, x: i32, y: i32, z: i32) -> usize {
        (((x - MIN_X) as usize) * 128 + (y as usize)) * (MAX_Z - MIN_Z + 1) as usize
            + (z - MIN_Z) as usize
    }

    fn in_range(&self, x: i32, z: i32) -> bool {
        (MIN_X..=MAX_X).contains(&x) && (MIN_Z..=MAX_Z).contains(&z)
    }

    #[allow(clippy::too_many_arguments)]
    fn fill(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, z0: i32, z1: i32, v: u8) {
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    if self.in_range(x, z) && (0..128).contains(&y) {
                        let i = self.idx(x, y, z);
                        self.blocks[i] = v;
                    }
                }
            }
        }
    }
}

impl BlockWorld for FeatureWorld {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) || !self.in_range(x, z) {
            return 0;
        }
        self.blocks[self.idx(x, y, z)]
    }

    fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool {
        if !(0..128).contains(&y) || !self.in_range(x, z) {
            return false;
        }
        let i = self.idx(x, y, z);
        self.blocks[i] = tile;
        true
    }

    fn get_material(&self, x: i32, y: i32, z: i32) -> Material {
        match self.get_tile(x, y, z) {
            0 => materials::AIR,
            9 => materials::WATER,
            12 => materials::SAND,
            _ => materials::STONE,
        }
    }

    fn get_raw_brightness(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        15
    }

    fn can_see_sky(&self, _x: i32, _y: i32, _z: i32) -> bool {
        true
    }
}

#[derive(Debug)]
struct Case {
    kind: String,
    seed: i64,
    x: i32,
    y: i32,
    z: i32,
    count: i32,
    tile: u8,
    placed: i64,
    world_fn: String,
    after_random: i64,
}

fn parse_cases(json: &str) -> Vec<Case> {
    let mut out = Vec::new();
    for line in json.lines() {
        let t = line.trim().trim_end_matches(',');
        let Some(rest) = t.strip_prefix("{\"afterRandom\": ") else {
            continue;
        };
        let mut c = Case {
            kind: String::new(),
            seed: 0,
            x: 0,
            y: 0,
            z: 0,
            count: 0,
            tile: 0,
            placed: 0,
            world_fn: String::new(),
            after_random: 0,
        };
        let fe = rest.find(',').expect("afterRandom 后逗号");
        c.after_random = rest[..fe].trim().parse().expect("afterRandom");
        let mut idx = fe + 1;
        while idx < rest.len() {
            let Some(q) = rest[idx..].find('"') else {
                break;
            };
            let ks = idx + q + 1;
            let Some(q2) = rest[ks..].find('"') else {
                break;
            };
            let key = &rest[ks..ks + q2];
            let after = ks + q2 + 1;
            let Some(colon) = rest[after..].find(':') else {
                break;
            };
            let vs = after + colon + 1;
            let ve = rest[vs..]
                .find([',', '}'])
                .map(|x| vs + x)
                .unwrap_or(rest.len());
            let v = rest[vs..ve].trim().trim_matches('"');
            match key {
                "count" => c.count = v.parse().expect("count"),
                "kind" => c.kind = v.to_string(),
                "placed" => c.placed = v.parse().expect("placed"),
                "seed" => c.seed = v.parse().expect("seed"),
                "tile" => c.tile = v.parse().expect("tile"),
                "world_fn" => c.world_fn = v.to_string(),
                "x" => c.x = v.parse().expect("x"),
                "y" => c.y = v.parse().expect("y"),
                "z" => c.z = v.parse().expect("z"),
                _ => {}
            }
            idx = ve + 1;
        }
        out.push(c);
    }
    out
}

#[test]
fn simple_features_match_cpp() {
    mth::init_mth();
    let json = read_golden("simple_features/cases.json");
    let cases = parse_cases(&json);
    assert_eq!(cases.len(), 7, "golden 用例数量");

    for c in &cases {
        let mut world = FeatureWorld::new();
        match c.kind.as_str() {
            "clay" => {
                // 与生成器相同的初始世界
                world.fill(MIN_X, MAX_X, 0, 33, MIN_Z, MAX_Z, 12);
                world.fill(MIN_X, MAX_X, 34, 45, MIN_Z, MAX_Z, 9);
                world.set_tile_no_update(c.x, c.y, c.z, 9);
            }
            "cactus" => world.fill(MIN_X, MAX_X, 0, 60, MIN_Z, MAX_Z, 12),
            "flower" => world.fill(MIN_X, MAX_X, 0, 60, MIN_Z, MAX_Z, 2),
            other => panic!("未知 kind: {other}"),
        }

        let mut random = Random::new(c.seed);
        match c.kind.as_str() {
            "clay" => {
                ClayFeature::new(c.count).place(&mut world, &mut random, c.x, c.y, c.z);
            }
            "cactus" => {
                CactusFeature.place(&mut world, &mut random, c.x, c.y, c.z);
            }
            _ => {
                FlowerFeature::new(c.tile).place(&mut world, &mut random, c.x, c.y, c.z);
            }
        }

        let placed = world
            .blocks
            .iter()
            .filter(|&&b| b == 82 || b == 81 || b == 37 || b == 38)
            .count() as i64;
        assert_eq!(placed, c.placed, "{} seed {} 的放置数量", c.kind, c.seed);

        let actual = format!("{:016x}", fnv1a64(&world.blocks));
        assert_eq!(
            actual, c.world_fn,
            "{} seed {} 的世界哈希不一致",
            c.kind, c.seed
        );

        let after = i64::from(random.next_int());
        assert_eq!(
            after, c.after_random,
            "{} seed {} 的随机数消耗序列不一致",
            c.kind, c.seed
        );
    }
}

#[test]
fn golden_covers_all_three_features() {
    let json = read_golden("simple_features/cases.json");
    let cases = parse_cases(&json);
    assert!(cases.iter().any(|c| c.kind == "clay"));
    assert!(cases.iter().any(|c| c.kind == "cactus"));
    assert!(cases.iter().any(|c| c.kind == "flower"));
    // clay 至少有一个用例真正放置了方块
    assert!(
        cases.iter().any(|c| c.kind == "clay" && c.placed > 0),
        "clay 应有非零放置的用例（否则覆盖不到替换逻辑）"
    );
}
