//! DungeonFeature golden 对拍（PORT-WORLD-015，L1）。
//!
//! `tests/golden/dungeon/cases.json` 由 C++ 侧逐行复刻生成。
//! 每例比对：世界 FNV 哈希 + 各类方块计数 + 消耗后 random 状态。

use mc_core::mth;
use mc_core::random::Random;
use mc_world::feature::{BlockArray, DungeonFeature};
use std::path::PathBuf;

const W: usize = 16;
const H: usize = 128;
const D: usize = 16;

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

/// 与 C++ 侧 `CaveArray` 完全相同的布局：`(x * 16 + z) * 128 + y`。
struct CaveArray {
    blocks: Vec<u8>,
}

impl CaveArray {
    fn new() -> Self {
        CaveArray {
            blocks: vec![0u8; W * H * D],
        }
    }

    fn idx(x: i32, y: i32, z: i32) -> usize {
        ((x as usize) * 16 + (z as usize)) * 128 + (y as usize)
    }

    fn in_range(x: i32, y: i32, z: i32) -> bool {
        (0..16).contains(&x) && (0..16).contains(&z) && (0..128).contains(&y)
    }
}

impl BlockArray for CaveArray {
    fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if !Self::in_range(x, y, z) {
            return 0;
        }
        self.blocks[Self::idx(x, y, z)]
    }

    fn set(&mut self, x: i32, y: i32, z: i32, value: u8) {
        if !Self::in_range(x, y, z) {
            return;
        }
        self.blocks[Self::idx(x, y, z)] = value;
    }
}

/// 与 C++ 侧 `caveFillDirtGround` 逐行相同：地表全 dirt（初始草数 0）。
fn fill_dirt_ground(a: &mut CaveArray, seed: i64) {
    let mut rnd = Random::new(seed);
    for x in 0..16 {
        for z in 0..16 {
            let h = 50 + rnd.next_int_bounded(20);
            for y in 0..128 {
                let v = if y < h - 4 {
                    1
                } else if y < h {
                    3
                } else {
                    0
                };
                a.set(x, y, z, v);
            }
        }
    }
    for _ in 0..8 {
        let cx = rnd.next_int_bounded(16);
        let cz = rnd.next_int_bounded(16);
        let cy = 46 + rnd.next_int_bounded(22);
        let r = 1 + rnd.next_int_bounded(3);
        for x in (cx - r)..=(cx + r) {
            for y in (cy - r)..=(cy + r) {
                for z in (cz - r)..=(cz + r) {
                    let d = (x - cx) * (x - cx) + (y - cy) * (y - cy) + (z - cz) * (z - cz);
                    if d <= r * r {
                        a.set(x, y, z, 0);
                    }
                }
            }
        }
    }
}

/// 与 C++ 侧 `caveFillTerrain` 逐行相同的「可重复地形」。
fn fill_terrain(a: &mut CaveArray, seed: i64) {
    let mut rnd = Random::new(seed);
    for x in 0..16 {
        for z in 0..16 {
            let h = 50 + rnd.next_int_bounded(20);
            for y in 0..128 {
                let v = if y < h - 4 {
                    1
                } else if y < h {
                    3
                } else if y == h {
                    2
                } else {
                    0
                };
                a.set(x, y, z, v);
            }
        }
    }
    for i in 0..6 {
        let cx = rnd.next_int_bounded(16);
        let cz = rnd.next_int_bounded(16);
        // 与 C++ 侧一致：偶数号隧道在地下，奇数号隧道在地表附近
        let cy = if i % 2 == 0 {
            12 + rnd.next_int_bounded(40)
        } else {
            48 + rnd.next_int_bounded(24)
        };
        let r = 1 + rnd.next_int_bounded(3);
        for x in (cx - r)..=(cx + r) {
            for y in (cy - r)..=(cy + r) {
                for z in (cz - r)..=(cz + r) {
                    let d = (x - cx) * (x - cx) + (y - cy) * (y - cy) + (z - cz) * (z - cz);
                    if d <= r * r {
                        a.set(x, y, z, 0);
                    }
                }
            }
        }
    }
}

#[derive(Debug)]
struct Case {
    scene: String,
    level_seed: i64,
    x_offs: i32,
    z_offs: i32,
    air: i64,
    rock: i64,
    dirt: i64,
    grass: i64,
    lava: i64,
    water: i64,
    grass_placed: i64,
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
            level_seed: parse_i64(t, "levelSeed"),
            x_offs: parse_i64(t, "xOffs") as i32,
            z_offs: parse_i64(t, "zOffs") as i32,
            air: parse_i64(t, "air"),
            rock: parse_i64(t, "rock"),
            dirt: parse_i64(t, "dirt"),
            grass: parse_i64(t, "grass"),
            lava: parse_i64(t, "lava"),
            water: parse_i64(t, "water"),
            grass_placed: parse_i64(t, "grass_placed"),
            blocks_fn: field(t, "blocks_fn").to_string(),
            after_random: parse_i64(t, "afterRandom"),
        });
    }
    out
}

fn build_scene(c: &Case) -> CaveArray {
    let mut world = CaveArray::new();
    match c.scene.as_str() {
        "plain" => {
            for x in 0..16 {
                for y in 0..128 {
                    for z in 0..16 {
                        world.set(x, y, z, 1);
                    }
                }
            }
        }
        "terrain" => fill_terrain(&mut world, c.level_seed),
        "dirt_ground" => fill_dirt_ground(&mut world, c.level_seed),
        "calm_water" => {
            fill_terrain(&mut world, c.level_seed);
            // 平静水 id=9
            for x in 0..16 {
                for z in 0..16 {
                    for y in 20..=22 {
                        world.set(x, y, z, 9);
                    }
                }
            }
        }
        "watery" => {
            fill_terrain(&mut world, c.level_seed);
            for x in 0..16 {
                for z in 0..16 {
                    for y in 20..=22 {
                        world.set(x, y, z, 8);
                    }
                }
            }
        }
        other => panic!("未知 scene: {other}"),
    }
    world
}

#[test]
fn golden_dungeon_matches_cpp() {
    // 源 `Mth::initMth()` 由生成器 main 调用；Rust 侧必须在任何 `mth::sin`/`mth::cos`
    // 之前初始化查表，否则全部返回 0（初版漏掉此调用，导致「一个空气格都雕不出」）。
    mth::init_mth();

    let json = read_golden("dungeon/cases.json");
    let cases = parse_cases(&json);
    assert!(!cases.is_empty(), "golden 用例为空");

    for c in &cases {
        let mut world = build_scene(c);
        let mut feat = DungeonFeature::new();
        feat.apply(c.level_seed, &mut world, c.x_offs, c.z_offs);

        let count =
            |pred: &dyn Fn(u8) -> bool| world.blocks.iter().filter(|&&b| pred(b)).count() as i64;
        assert_eq!(count(&|b| b == 0), c.air, "scene {} 的空气数", c.scene);
        assert_eq!(count(&|b| b == 1), c.rock, "scene {} 的岩石数", c.scene);
        assert_eq!(count(&|b| b == 2), c.grass, "scene {} 的草数", c.scene);
        assert_eq!(count(&|b| b == 3), c.dirt, "scene {} 的土数", c.scene);
        assert_eq!(count(&|b| b == 10), c.lava, "scene {} 的岩浆数", c.scene);
        assert_eq!(
            count(&|b| b == 8 || b == 9),
            c.water,
            "scene {} 的水数",
            c.scene
        );

        let h = format!("{:016x}", fnv1a64(&world.blocks));
        assert_eq!(h, c.blocks_fn, "scene {} 的世界哈希", c.scene);

        assert_eq!(
            feat.grass_placed, c.grass_placed,
            "scene {} 的种草分支次数",
            c.scene
        );

        let after = i64::from(feat.random.next_int());
        assert_eq!(after, c.after_random, "scene {} 的随机消耗", c.scene);
    }
}

/// 分支覆盖自检。
#[test]
fn golden_dungeon_covers_all_branches() {
    let json = read_golden("dungeon/cases.json");
    let cases = parse_cases(&json);

    assert!(cases.iter().any(|c| c.air > 0), "应至少雕出一个空气格");
    assert!(cases.iter().any(|c| c.lava > 0), "应覆盖 y<10 的岩浆分支");
    assert!(
        cases.iter().any(|c| c.scene == "watery" && c.water > 0),
        "应覆盖水检测场景"
    );
    assert!(
        cases.iter().any(|c| c.scene == "plain" && c.air == 0),
        "应覆盖「该区块没有洞穴」的路径"
    );
    // 种草分支：源写的是 `blocks[p - 1] = grass`，而 p 比 yy 大 1，
    // 因此实际改的是 y = yy 的 dirt（见 §6 D-1）。
    assert!(
        cases.iter().any(|c| c.grass_placed > 0),
        "应覆盖 dirt→grass 的种草分支"
    );
    // 对照组：地表全 dirt 的场景一次都没触发（证明不是「无脑种草」）
    assert!(
        cases
            .iter()
            .filter(|c| c.scene == "dirt_ground")
            .all(|c| c.grass == 0),
        "dirt_ground 场景不应种草（该布局下分支不可达）"
    );
}

/// **本卡最关键的发现**：DungeonFeature 与 LargeCaveFeature **行为完全等价**。
///
/// 表面上 `DungeonFeature.cpp:127` 缺少 `LargeCaveFeature.h:129` 的
/// `if (xd*xd + zd*zd < 1)` 门控，看似不等价。但该门控是**纯性能优化**：
/// 内层判定是 `yd > -0.7 && xd*xd + yd*yd + zd*zd < 1`，而 `yd*yd >= 0`，
/// 故 `xd²+yd²+zd² < 1` **必然蕴含** `xd²+zd² < 1`。门控为假时内层判定也必为假。
///
/// 本测试把这条推理变成可执行断言：大量输入下两者结果必须**逐字节相同**。
/// 若哪天两者不同，说明有人把内层判定改坏了。
#[test]
fn dungeon_is_equivalent_to_large_cave() {
    use mc_world::feature::LargeCaveFeature;

    mth::init_mth();

    let mut total = 0;
    for s in 1..=60i64 {
        let seed = s * 7919 + 13;
        let xo = (s % 11) as i32 - 5;
        let zo = (s % 9) as i32 - 4;

        let mut a = CaveArray::new();
        for x in 0..16 {
            for y in 0..128 {
                for z in 0..16 {
                    a.set(x, y, z, 1);
                }
            }
        }
        let mut b = CaveArray::new();
        b.blocks.copy_from_slice(&a.blocks);

        let mut cave = LargeCaveFeature::new();
        cave.apply(seed, &mut a, xo, zo);
        let mut dungeon = DungeonFeature::new();
        dungeon.apply(seed, &mut b, xo, zo);

        assert_eq!(
            a.blocks, b.blocks,
            "seed={seed} off=({xo},{zo})：xz 门控是纯优化，两者必须逐字节相同"
        );
        assert_eq!(
            cave.grass_placed, dungeon.grass_placed,
            "seed={seed}：种草分支次数也必须相同"
        );
        total += 1;
    }
    assert!(total > 0);
}

/// 门控确实冗余的**直接**证明：把门控写成断言，扫描整个参数空间。
#[test]
fn xz_gate_is_implied_by_full_ellipsoid() {
    // 对 xd/zd 的取值网格，验证 `xd²+yd²+zd² < 1` ⇒ `xd²+zd² < 1`
    let mut checked = 0;
    for xi in -40..=40 {
        for zi in -40..=40 {
            for yi in -40..=40 {
                let xd = xi as f32 / 20.0;
                let yd = yi as f32 / 20.0;
                let zd = zi as f32 / 20.0;
                if xd * xd + yd * yd + zd * zd < 1.0 {
                    assert!(
                        xd * xd + zd * zd < 1.0,
                        "xd²+yd²+zd²<1 必须蕴含 xd²+zd²<1（xd={xd} yd={yd} zd={zd}）"
                    );
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 100, "应扫描到足够多的内部点（实际 {checked}）");
}
