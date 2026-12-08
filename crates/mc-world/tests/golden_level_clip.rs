//! `Level::clip` 体素遍历 golden 对拍（PORT-WORLD-021，L0）。

use mc_world::collision::{
    level_clip, stair_clip, tile_aabb, tile_clip, ClipLevel, CollisionLevel,
};
use mc_world::phys::{HitResult, Vec3, AABB};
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

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn vec_bits(v: &Vec3) -> String {
    format!("{}:{}:{}", bits(v.x), bits(v.y), bits(v.z))
}

fn parse_bits3(s: &str) -> Vec3 {
    let parts: Vec<&str> = s.split(':').collect();
    Vec3::new(
        f32::from_bits(u32::from_str_radix(parts[0], 16).expect("hex")),
        f32::from_bits(u32::from_str_radix(parts[1], 16).expect("hex")),
        f32::from_bits(u32::from_str_radix(parts[2], 16).expect("hex")),
    )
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

fn field_i32(line: &str, key: &str) -> i32 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

struct World {
    cells: HashMap<(i32, i32, i32), (u8, i32)>,
}

impl World {
    fn new() -> Self {
        World {
            cells: HashMap::new(),
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, id: u8, data: i32) {
        self.cells.insert((x, y, z), (id, data));
    }

    fn build(&mut self, scene: &str) {
        match scene {
            "single" => self.set(1, 0, 0, 1, 0),
            "row" => {
                for x in 1..=5 {
                    self.set(x, 0, 0, 1, 0);
                }
            }
            "water" => {
                self.set(1, 0, 0, 9, 0);
                self.set(2, 0, 0, 9, 1);
            }
            "stair" => self.set(1, 0, 0, 53, 0),
            "start_inside" => {
                self.set(0, 0, 0, 1, 0);
                self.set(1, 0, 0, 1, 0);
            }
            "flower" => {
                self.set(1, 0, 0, 37, 0);
                self.set(2, 0, 0, 1, 0);
            }
            "shell" => {
                for x in -1..=1 {
                    for y in -1..=1 {
                        for z in -1..=1 {
                            if x == 0 && y == 0 && z == 0 {
                                continue;
                            }
                            self.set(x, y, z, 1, 0);
                        }
                    }
                }
            }
            "floor" => {
                for x in -3..=3 {
                    for z in -3..=3 {
                        self.set(x, -1, z, 1, 0);
                    }
                }
            }
            "pillar" => {
                for y in 0..=5 {
                    self.set(1, y, 0, 1, 0);
                }
            }
            "negative" => {
                for x in -5..=-1 {
                    self.set(x, -3, -3, 1, 0);
                }
            }
            "mixed" => {
                self.set(1, 0, 0, 1, 0);
                self.set(2, 0, 0, 53, 0);
                self.set(3, 0, 0, 9, 0);
                self.set(4, 0, 0, 1, 0);
            }
            other => panic!("未知场景: {other}"),
        }
    }
}

impl CollisionLevel for World {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.cells.get(&(x, y, z)).map(|v| v.0).unwrap_or(0)
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.cells.get(&(x, y, z)).map(|v| v.1).unwrap_or(0)
    }

    fn has_chunk_at(&self, _x: i32, _y: i32, _z: i32) -> bool {
        true
    }
}

impl ClipLevel for World {
    fn tile_may_pick(&self, id: u8, data: i32, liquid: bool) -> bool {
        if (8..=11).contains(&id) {
            return liquid && data == 0;
        }
        true
    }

    fn tile_aabb_at(&self, id: u8, _data: i32, x: i32, y: i32, z: i32) -> Option<AABB> {
        // 液体/花/火把等恒返回 NULL 的类
        if matches!(id, 8..=11 | 30 | 37 | 38 | 50 | 51 | 63 | 68 | 78 | 83) {
            return None;
        }
        tile_aabb(id, x, y, z).or_else(|| {
            Some(AABB::new(
                x as f32,
                y as f32,
                z as f32,
                x as f32 + 1.0,
                y as f32 + 1.0,
                z as f32 + 1.0,
            ))
        })
    }

    fn tile_clip_at(
        &self,
        id: u8,
        data: i32,
        x: i32,
        y: i32,
        z: i32,
        a: &Vec3,
        b: &Vec3,
    ) -> HitResult {
        if matches!(id, 53 | 67 | 108 | 109 | 114 | 128 | 156) {
            return stair_clip(self, x, y, z, a, b);
        }
        let shape = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let _ = data;
        tile_clip(&shape, x, y, z, a, b)
    }
}

#[test]
fn golden_level_clip_matches_cpp() {
    let json = read_golden("collision/level_clip.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"a\": "))
        .collect();
    assert!(!lines.is_empty(), "level_clip golden 为空");

    let mut hits = 0;
    let mut misses = 0;
    let mut faces = std::collections::HashSet::new();
    for line in lines {
        let a = parse_bits3(field(line, "a"));
        let b = parse_bits3(field(line, "b"));
        let liquid = field_i32(line, "liquid") == 1;
        let solid_only = field_i32(line, "solid_only") == 1;
        let scene = field(line, "scene");
        let want_hit = field_i32(line, "hit") == 1;
        let want_face = field_i32(line, "face");
        let want_pos = parse_bits3(field(line, "pos"));
        let want_tx = field_i32(line, "tx");
        let want_ty = field_i32(line, "ty");
        let want_tz = field_i32(line, "tz");

        let mut world = World::new();
        world.build(scene);

        let got = level_clip(&world, &a, &b, liquid, solid_only);
        assert_eq!(got.is_hit(), want_hit, "命中: {line}");
        if want_hit {
            assert_eq!(got.f, want_face, "face: {line}");
            assert_eq!(vec_bits(&got.pos), vec_bits(&want_pos), "pos: {line}");
            assert_eq!(
                (got.x, got.y, got.z),
                (want_tx, want_ty, want_tz),
                "方块坐标: {line}"
            );
            hits += 1;
            faces.insert(want_face);
        } else {
            misses += 1;
        }
    }
    assert!(hits > 200, "命中用例太少: {hits}");
    assert!(misses > 500, "未命中用例太少: {misses}");
    for f in 0..=5 {
        assert!(faces.contains(&f), "face={f} 未被覆盖");
    }
}

/// 起点所在方块**永不**被拾取（循环开头同格即返回）。
#[test]
fn start_cell_is_never_picked() {
    let mut world = World::new();
    world.set(0, 0, 0, 1, 0);
    world.set(1, 0, 0, 1, 0);

    // 起点在 (0,0,0) 格内，射向 +x
    let a = Vec3::new(0.5, 0.5, 0.5);
    let b = Vec3::new(10.5, 0.5, 0.5);
    let hit = level_clip(&world, &a, &b, false, false);
    assert!(hit.is_hit());
    assert_ne!((hit.x, hit.y, hit.z), (0, 0, 0), "起点格不应被拾取");
    assert_eq!((hit.x, hit.y, hit.z), (1, 0, 0));
}

/// 短射线（止于起点格内）返回 NO_HIT。
#[test]
fn short_ray_within_start_cell_returns_no_hit() {
    let mut world = World::new();
    world.set(0, 0, 0, 1, 0);
    let a = Vec3::new(0.1, 0.5, 0.5);
    let b = Vec3::new(0.9, 0.5, 0.5);
    let hit = level_clip(&world, &a, &b, false, false);
    assert!(!hit.is_hit(), "同格内不应命中");
}

/// `liquid` 开关控制水能否被拾取。
#[test]
fn liquid_flag_controls_water_picking() {
    let mut world = World::new();
    world.set(1, 0, 0, 9, 0); // calmWater data=0
    let a = Vec3::new(0.5, 0.5, 0.5);
    let b = Vec3::new(10.5, 0.5, 0.5);

    // liquid=false ⇒ 水不可拾取
    assert!(!level_clip(&world, &a, &b, false, false).is_hit());
    // liquid=true ⇒ 可拾取
    assert!(level_clip(&world, &a, &b, true, false).is_hit());
}

/// 水的 `data != 0` 时即使 liquid=true 也不可拾取。
#[test]
fn water_with_nonzero_data_is_not_pickable() {
    let mut world = World::new();
    world.set(1, 0, 0, 9, 1);
    let a = Vec3::new(0.5, 0.5, 0.5);
    let b = Vec3::new(10.5, 0.5, 0.5);
    assert!(!level_clip(&world, &a, &b, true, false).is_hit());
}

/// `solidOnly` 跳过无碰撞箱的方块（花）。
#[test]
fn solid_only_skips_flower() {
    let mut world = World::new();
    world.set(1, 0, 0, 37, 0); // 花：无碰撞箱
    world.set(2, 0, 0, 1, 0); // 石头
    let a = Vec3::new(0.5, 0.5, 0.5);
    let b = Vec3::new(10.5, 0.5, 0.5);

    // solidOnly=false ⇒ 花可被拾取（花 mayPick 默认 true，clip 用满格形状）
    let hit = level_clip(&world, &a, &b, false, false);
    assert!(hit.is_hit());
    assert_eq!((hit.x, hit.y, hit.z), (1, 0, 0), "不跳过时应命中花");

    // solidOnly=true ⇒ 跳过花，命中石头
    let hit = level_clip(&world, &a, &b, false, true);
    assert!(hit.is_hit());
    assert_eq!((hit.x, hit.y, hit.z), (2, 0, 0), "solidOnly 应跳过花");
}

/// NaN 输入返回 NO_HIT。
#[test]
fn nan_input_returns_no_hit() {
    let world = World::new();
    let a = Vec3::new(f32::NAN, 0.5, 0.5);
    let b = Vec3::new(10.5, 0.5, 0.5);
    assert!(!level_clip(&world, &a, &b, false, false).is_hit());

    let a = Vec3::new(0.5, 0.5, 0.5);
    let b = Vec3::new(f32::NAN, 0.5, 0.5);
    assert!(!level_clip(&world, &a, &b, false, false).is_hit());
}

/// 起点格有方块 + 长射线：验证「同格提前返回」不可省略。
///
/// 若删掉该检查，循环会从起点格继续推进并可能命中**起点格自己的邻格**，
/// 或者因 face 计算走偏而返回错误结果。
#[test]
fn start_cell_with_block_does_not_short_circuit_wrongly() {
    let mut world = World::new();
    // 起点格 (0,0,0) 和 +x 邻格都放方块
    world.set(0, 0, 0, 1, 0);
    world.set(1, 0, 0, 1, 0);
    let a = Vec3::new(0.5, 0.5, 0.5);
    let b = Vec3::new(10.5, 0.5, 0.5);
    let hit = level_clip(&world, &a, &b, false, false);
    assert!(hit.is_hit());
    assert_eq!(
        (hit.x, hit.y, hit.z),
        (1, 0, 0),
        "应命中 +x 邻格，不是起点格"
    );
    assert_eq!(hit.f, 4, "应从 x0 面射入");
}

/// 非对称斜射线：x 与 y 距离恰好相等，区分 `<` 与 `<=`。
///
/// 射线 (0.5,0.5,0.5) → (10.5,10.5,0.5)，xd=yd=10，xDist == yDist == 0.05。
/// 源用 `xDist < yDist`（**严格**）⇒ 条件为假，走 **y 分支**：
/// 新位置 = (1.0, 1.0, 0.5)，查询 (1,1,0)。
/// 若写成 `<=` ⇒ 走 x 分支：新位置 = (1.0, 0.5, 0.5)，查询 (1,0,0)。
///
/// 在 (1,0,0) 与 (1,1,0) 各放一块，看命中哪个即可区分。
#[test]
fn equal_distance_prefers_y_branch() {
    let mut world = World::new();
    world.set(1, 0, 0, 1, 0); // x 分支会先看到这块
    world.set(1, 1, 0, 1, 0); // y 分支会先看到这块
    let a = Vec3::new(0.5, 0.5, 0.5);
    let b = Vec3::new(10.5, 10.5, 0.5);
    let hit = level_clip(&world, &a, &b, false, false);
    assert!(hit.is_hit(), "应命中其中一块");
    assert_eq!(
        (hit.x, hit.y, hit.z),
        (1, 1, 0),
        "等距时应走 y 分支（严格 < 使 x 分支条件为假）"
    );
}

/// 终点含 NaN 时返回 NO_HIT（循环内只检查 a，故入口检查不可省）。
///
/// 删掉入口 NaN 检查后，b 的 NaN 会让 xTile1 等变成未定义，
/// 循环内的 a 检查捕获不到。
#[test]
fn nan_endpoint_requires_entry_check() {
    let mut world = World::new();
    world.set(1, 0, 0, 1, 0);
    let a = Vec3::new(0.5, 0.5, 0.5);
    let b = Vec3::new(f32::NAN, 0.5, 0.5);
    let hit = level_clip(&world, &a, &b, false, false);
    assert!(!hit.is_hit(), "终点 NaN 必须返回 NO_HIT");
}
