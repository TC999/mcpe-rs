//! SpringFeature golden 对拍（PORT-WORLD-012，L1）。
//!
//! 覆盖 6 种场景：生成 / 两个空邻 / 上方非 rock / 自身非空非 rock / 四邻全 rock。

use mc_core::random::Random;
use mc_world::feature::{BlockWorld, SpringFeature};
use mc_world::material::Material;
use std::collections::HashMap;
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

/// 与 C++ 侧 `FeatureWorld` 相同的布局（-48..48 x 0..127 x -48..48）。
struct FeatureWorld {
    blocks: HashMap<(i32, i32, i32), u8>,
    /// 用于哈希的稠密数组，与 C++ 侧布局一致
    dense: Vec<u8>,
}

const MIN_X: i32 = -48;
const MAX_X: i32 = 48;
const MIN_Z: i32 = -48;
const MAX_Z: i32 = 48;

impl FeatureWorld {
    fn new() -> Self {
        let w = (MAX_X - MIN_X + 1) as usize;
        let d = (MAX_Z - MIN_Z + 1) as usize;
        FeatureWorld {
            blocks: HashMap::new(),
            dense: vec![0u8; w * 128 * d],
        }
    }

    fn idx(x: i32, y: i32, z: i32) -> usize {
        (((x - MIN_X) as usize) * 128 + (y as usize)) * (MAX_Z - MIN_Z + 1) as usize
            + (z - MIN_Z) as usize
    }

    fn in_range(x: i32, y: i32, z: i32) -> bool {
        (MIN_X..=MAX_X).contains(&x) && (MIN_Z..=MAX_Z).contains(&z) && (0..128).contains(&y)
    }

    #[allow(clippy::too_many_arguments)]
    fn fill(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, z0: i32, z1: i32, v: u8) {
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    if Self::in_range(x, y, z) {
                        let i = Self::idx(x, y, z);
                        self.dense[i] = v;
                        self.blocks.insert((x, y, z), v);
                    }
                }
            }
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, v: u8) {
        if Self::in_range(x, y, z) {
            let i = Self::idx(x, y, z);
            self.dense[i] = v;
            self.blocks.insert((x, y, z), v);
        }
    }
}

impl BlockWorld for FeatureWorld {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        if !Self::in_range(x, y, z) {
            return 0;
        }
        self.dense[Self::idx(x, y, z)]
    }

    fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool {
        if !Self::in_range(x, y, z) {
            return false;
        }
        let i = Self::idx(x, y, z);
        self.dense[i] = tile;
        self.blocks.insert((x, y, z), tile);
        true
    }

    fn get_material(&self, _x: i32, _y: i32, _z: i32) -> Material {
        mc_world::material::materials::STONE
    }

    fn get_raw_brightness(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        0
    }

    fn can_see_sky(&self, _x: i32, _y: i32, _z: i32) -> bool {
        false
    }
}

#[derive(Debug)]
struct Case {
    scene: String,
    seed: i64,
    tile: u8,
    ret: i32,
    placed: i64,
    blocks_fn: String,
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
            scene: String::new(),
            seed: 0,
            tile: 0,
            ret: 0,
            placed: 0,
            blocks_fn: String::new(),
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
                "placed" => c.placed = v.parse().expect("placed"),
                "ret" => c.ret = v.parse().expect("ret"),
                "scene" => c.scene = v.to_string(),
                "seed" => c.seed = v.parse().expect("seed"),
                "tile" => c.tile = v.parse().expect("tile"),
                _ => {}
            }
            idx = ve + 1;
        }
        out.push(c);
    }
    out
}

#[test]
fn spring_matches_cpp() {
    let json = read_golden("spring/cases.json");
    let cases = parse_cases(&json);
    assert_eq!(cases.len(), 10, "golden 用例数量");

    for c in &cases {
        let mut world = FeatureWorld::new();
        let (x, y, z) = (0, 32, 0);

        match c.scene.as_str() {
            "place" => {
                world.fill(-2, 2, 30, 34, -2, 2, 1);
                world.set(x, y, z, 0);
                world.set(x, y, z + 1, 0);
            }
            "two_holes" => {
                world.fill(-2, 2, 30, 34, -2, 2, 1);
                world.set(x, y, z, 0);
                world.set(x, y, z + 1, 0);
                world.set(x, y, z - 1, 0);
            }
            "no_top" => {
                world.fill(-2, 2, 30, 34, -2, 2, 1);
                world.set(x, y + 1, z, 0);
                world.set(x, y, z, 0);
                world.set(x, y, z + 1, 0);
            }
            "self_grass" => {
                world.fill(-2, 2, 30, 34, -2, 2, 1);
                world.set(x, y, z, 2);
                world.set(x, y, z + 1, 0);
            }
            "grass_neighbor" => {
                world.fill(-2, 2, 30, 34, -2, 2, 1);
                world.set(x, y, z, 0);
                world.set(x, y, z + 1, 0);
                world.set(x - 1, y, z, 2);
            }
            "asym_hole" => {
                world.fill(-2, 2, 30, 34, -2, 2, 1);
                world.set(x, y, z, 0);
                world.set(x - 1, y, z, 0);
            }
            "no_bottom" => {
                world.fill(-2, 2, 30, 34, -2, 2, 1);
                world.set(x, y - 1, z, 0);
                world.set(x, y, z, 0);
                world.set(x, y, z + 1, 0);
            }
            "self_rock" => {
                world.fill(-2, 2, 30, 34, -2, 2, 1);
                // 自身保持 rock，四邻放一个空
                world.set(x, y, z + 1, 0);
            }
            "all_rock" => {
                world.fill(-2, 2, 30, 34, -2, 2, 1);
                world.set(x, y, z, 0);
            }
            other => panic!("未知 scene: {other}"),
        }

        let mut random = Random::new(c.seed);
        let ret = SpringFeature::new(c.tile).place(&mut world, &mut random, x, y, z);

        assert_eq!(
            i32::from(ret),
            c.ret,
            "scene {} 的返回值（源恒 true 或提前 false）",
            c.scene
        );

        let placed = world.dense.iter().filter(|&&b| b == 8 || b == 10).count() as i64;
        assert_eq!(placed, c.placed, "scene {} 的放置数", c.scene);

        let h = format!("{:016x}", fnv1a64(&world.dense));
        assert_eq!(h, c.blocks_fn, "scene {} 的世界哈希", c.scene);

        let after = i64::from(random.next_int());
        assert_eq!(after, c.after_random, "scene {} 的随机消耗", c.scene);
    }
}

#[test]
fn golden_covers_both_return_paths() {
    let json = read_golden("spring/cases.json");
    let cases = parse_cases(&json);
    assert!(cases.iter().any(|c| c.ret == 1), "应覆盖返回 true 的路径");
    assert!(cases.iter().any(|c| c.ret == 0), "应覆盖返回 false 的路径");
    assert!(cases.iter().any(|c| c.placed > 0), "应覆盖实际生成");
    assert!(cases.iter().any(|c| c.placed == 0), "应覆盖不生成");
}
