//! Pine / Spruce golden 对拍（PORT-WORLD-011，L1）。
//!
//! 两种针叶树的树叶是分层锥形，与 Tree/Birch 的单层椭球不同。

use mc_core::random::Random;
use mc_world::feature::{BlockWorld, PineFeature, SpruceFeature};
use mc_world::material::Material;
use mc_world::tile_table::is_solid;
use std::path::PathBuf;

const MIN_X: i32 = -32;
const MAX_X: i32 = 32;
const MIN_Z: i32 = -32;
const MAX_Z: i32 = 32;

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

struct TreeWorld {
    blocks: Vec<u8>,
    data: Vec<u8>,
}

impl TreeWorld {
    fn new_ground() -> Self {
        let w = (MAX_X - MIN_X + 1) as usize;
        let d = (MAX_Z - MIN_Z + 1) as usize;
        let mut blocks = vec![0u8; w * 128 * d];
        for x in MIN_X..=MAX_X {
            for z in MIN_Z..=MAX_Z {
                for y in 0..=63 {
                    blocks[Self::idx(x, y, z)] = 2;
                }
            }
        }
        TreeWorld {
            data: vec![0u8; blocks.len()],
            blocks,
        }
    }

    fn idx(x: i32, y: i32, z: i32) -> usize {
        (((x - MIN_X) as usize) * 128 + (y as usize)) * (MAX_Z - MIN_Z + 1) as usize
            + (z - MIN_Z) as usize
    }

    fn in_range(x: i32, y: i32, z: i32) -> bool {
        (MIN_X..=MAX_X).contains(&x) && (MIN_Z..=MAX_Z).contains(&z) && (0..128).contains(&y)
    }
}

impl BlockWorld for TreeWorld {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        if !Self::in_range(x, y, z) {
            return 0;
        }
        self.blocks[Self::idx(x, y, z)]
    }

    fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool {
        self.set_tile_and_data_no_update(x, y, z, tile, 0)
    }

    fn set_tile_and_data_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8, data: i32) -> bool {
        if !Self::in_range(x, y, z) {
            return false;
        }
        let i = Self::idx(x, y, z);
        self.blocks[i] = tile;
        self.data[i] = data as u8;
        true
    }

    fn is_solid(&self, tile: u8) -> bool {
        is_solid(tile)
    }

    fn get_material(&self, x: i32, y: i32, z: i32) -> Material {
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
    kind: String,
    seed: i64,
    x: i32,
    y: i32,
    z: i32,
    placed: i64,
    blocks_fn: String,
    data_fn: String,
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
            placed: 0,
            blocks_fn: String::new(),
            data_fn: String::new(),
            after_random: 0,
        };
        let fe = rest.find(',').expect("逗号");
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
                "blocks_fn" => c.blocks_fn = v.to_string(),
                "data_fn" => c.data_fn = v.to_string(),
                "kind" => c.kind = v.to_string(),
                "placed" => c.placed = v.parse().expect("placed"),
                "seed" => c.seed = v.parse().expect("seed"),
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
fn conifers_match_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("conifer/cases.json");
    let cases = parse_cases(&json);
    assert_eq!(cases.len(), 8, "golden 用例数量");

    for c in &cases {
        let mut world = TreeWorld::new_ground();
        let mut random = Random::new(c.seed);

        match c.kind.as_str() {
            "pine" => {
                PineFeature.place(&mut world, &mut random, c.x, c.y, c.z);
            }
            "spruce" => {
                SpruceFeature.place(&mut world, &mut random, c.x, c.y, c.z);
            }
            other => panic!("未知 kind: {other}"),
        }

        let placed = world.blocks.iter().filter(|&&b| b == 17 || b == 18).count() as i64;
        assert_eq!(placed, c.placed, "{} seed {} 的放置数", c.kind, c.seed);

        let blocks_fn = format!("{:016x}", fnv1a64(&world.blocks));
        assert_eq!(
            blocks_fn, c.blocks_fn,
            "{} seed {} 的 blocks 哈希",
            c.kind, c.seed
        );

        let data_fn = format!("{:016x}", fnv1a64(&world.data));
        assert_eq!(
            data_fn, c.data_fn,
            "{} seed {} 的 data 哈希",
            c.kind, c.seed
        );

        let after = i64::from(random.next_int());
        assert_eq!(
            after, c.after_random,
            "{} seed {} 的随机消耗",
            c.kind, c.seed
        );
    }
}

#[test]
fn golden_covers_both_kinds() {
    let json = read_golden("conifer/cases.json");
    let cases = parse_cases(&json);
    assert!(cases.iter().any(|c| c.kind == "pine"));
    assert!(cases.iter().any(|c| c.kind == "spruce"));
    // 两者都应有非零放置
    assert!(cases.iter().any(|c| c.kind == "pine" && c.placed > 0));
    assert!(cases.iter().any(|c| c.kind == "spruce" && c.placed > 0));
}
