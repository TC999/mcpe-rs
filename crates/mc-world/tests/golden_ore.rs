//! OreFeature golden 对拍（PORT-WORLD-008，L1）。
//!
//! `tests/golden/ore/cases.json` 由 C++ 侧复刻的 OreFeature 生成（使用真实的 `Mth` 源实现）。
//! 本测试用同一初始世界、同一随机种子跑 Rust 实现，比对：
//!   1. 整个方块世界的 FNV 哈希（锁定精确放置位置）
//!   2. 放置数量
//!   3. 消耗后的 random 状态（锁定随机数消耗序列）

use mc_core::mth;
use mc_core::random::Random;
use mc_world::feature::{BlockWorld, OreFeature};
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

/// 与 C++ 侧 `SimpleWorld` 完全相同的布局：[x][y][z]，x/z 为 -48..48，y 为 0..127。
struct SimpleWorld {
    blocks: Vec<u8>,
}

impl SimpleWorld {
    fn new_rock() -> Self {
        let w = (MAX_X - MIN_X + 1) as usize;
        let d = (MAX_Z - MIN_Z + 1) as usize;
        SimpleWorld {
            blocks: vec![1u8; w * 128 * d],
        }
    }

    fn idx(&self, x: i32, y: i32, z: i32) -> usize {
        (((x - MIN_X) as usize) * 128 + (y as usize)) * (MAX_Z - MIN_Z + 1) as usize
            + (z - MIN_Z) as usize
    }

    fn in_range(&self, x: i32, z: i32) -> bool {
        (MIN_X..=MAX_X).contains(&x) && (MIN_Z..=MAX_Z).contains(&z)
    }
}

impl BlockWorld for SimpleWorld {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) {
            return 0;
        }
        if !self.in_range(x, z) {
            return 0;
        }
        self.blocks[self.idx(x, y, z)]
    }

    fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool {
        if !(0..128).contains(&y) {
            return false;
        }
        if !self.in_range(x, z) {
            return false;
        }
        let i = self.idx(x, y, z);
        self.blocks[i] = tile;
        true
    }

    fn get_material(&self, x: i32, y: i32, z: i32) -> mc_world::material::Material {
        match self.get_tile(x, y, z) {
            0 => mc_world::material::materials::AIR,
            _ => mc_world::material::materials::STONE,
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
    seed: i64,
    x: i32,
    y: i32,
    z: i32,
    tile: u8,
    count: i32,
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
            seed: 0,
            x: 0,
            y: 0,
            z: 0,
            tile: 0,
            count: 0,
            placed: 0,
            world_fn: String::new(),
            after_random: 0,
        };
        // 首个值 afterRandom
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
fn ore_feature_matches_cpp() {
    mth::init_mth();
    let json = read_golden("ore/cases.json");
    let cases = parse_cases(&json);
    assert_eq!(cases.len(), 6, "golden 用例数量");

    for c in &cases {
        let mut world = SimpleWorld::new_rock();
        let mut random = Random::new(c.seed);
        let feat = OreFeature::new(c.tile, c.count);
        feat.place(&mut world, &mut random, c.x, c.y, c.z);

        let placed = world.blocks.iter().filter(|&&b| b != 1).count() as i64;
        assert_eq!(placed, c.placed, "seed {} 的放置数量", c.seed);

        let actual_fn = format!("{:016x}", fnv1a64(&world.blocks));
        assert_eq!(
            actual_fn, c.world_fn,
            "seed {} 的方块世界哈希不一致（放置位置有差异）",
            c.seed
        );

        // 消耗后的 random 状态：锁定随机数消耗序列
        let after = i64::from(random.next_int());
        assert_eq!(
            after, c.after_random,
            "seed {} 的随机数消耗序列不一致",
            c.seed
        );
    }
}

#[test]
fn golden_covers_various_parameters() {
    let json = read_golden("ore/cases.json");
    let cases = parse_cases(&json);
    // 覆盖不同的 count 与 tile
    assert!(cases.iter().any(|c| c.count == 32));
    assert!(cases.iter().any(|c| c.count == 8));
    assert!(cases.iter().any(|c| c.tile == 16));
    assert!(cases.iter().any(|c| c.tile == 56));
    // 覆盖负坐标
    assert!(cases.iter().any(|c| c.x < 0));
    // 覆盖 y=0（椭球会下探到负 y，测试边界）
    assert!(cases.iter().any(|c| c.y == 0));
}
