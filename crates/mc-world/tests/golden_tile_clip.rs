//! `Tile::clip` 射线拾取 golden 对拍（PORT-WORLD-020，L0）。
//!
//! `tests/golden/collision/clip.json` 由 C++ 侧按源逐行复刻生成，
//! 逐位比较 `face` / `hit` / `pos`。

use mc_world::collision::{stair_clip, tile_clip, CollisionLevel};
use mc_world::phys::{Vec3, AABB};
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
    assert_eq!(parts.len(), 3, "位串应有三段: {s}");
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

/// C++ 侧形状名 → 方块局部形状。
fn shape_by_name(name: &str) -> AABB {
    match name {
        "full" => AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0),
        "lower_half" => AABB::new(0.0, 0.0, 0.0, 1.0, 0.5, 1.0),
        "upper_half" => AABB::new(0.0, 0.5, 0.0, 1.0, 1.0, 1.0),
        "cactus" => AABB::new(
            1.0 / 16.0,
            0.0,
            1.0 / 16.0,
            15.0 / 16.0,
            15.0 / 16.0,
            15.0 / 16.0,
        ),
        "fence_ns" => AABB::new(6.0 / 16.0, 0.0, 0.0, 10.0 / 16.0, 1.5, 1.0),
        "slab_z" => AABB::new(0.0, 0.0, 7.0 / 16.0, 1.0, 1.0, 9.0 / 16.0),
        "quarter" => AABB::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0),
        other => panic!("未知形状: {other}"),
    }
}

struct DynWorld {
    cells: HashMap<(i32, i32, i32), (u8, i32)>,
}

impl DynWorld {
    fn new() -> Self {
        DynWorld {
            cells: HashMap::new(),
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, id: u8, data: i32) {
        self.cells.insert((x, y, z), (id, data));
    }
}

impl CollisionLevel for DynWorld {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        self.cells.get(&(x, y, z)).map(|v| v.0).unwrap_or(0)
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        self.cells.get(&(x, y, z)).map(|v| v.1).unwrap_or(0)
    }

    fn has_chunk_at(&self, _x: i32, _y: i32, _z: i32) -> bool {
        true
    }
}

#[test]
fn golden_tile_clip_matches_cpp() {
    let json = read_golden("collision/clip.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"a\": ") && l.contains("shape"))
        .collect();
    assert!(!lines.is_empty(), "clip golden 为空");

    let mut hits = 0;
    let mut misses = 0;
    let mut faces = std::collections::HashSet::new();
    for line in lines {
        let a = parse_bits3(field(line, "a"));
        let b = parse_bits3(field(line, "b"));
        let xt = field_i32(line, "x");
        let yt = field_i32(line, "y");
        let zt = field_i32(line, "z");
        let shape = shape_by_name(field(line, "shape"));
        let want_hit = field_i32(line, "hit") == 1;
        let want_face = field_i32(line, "face");
        let want_pos = parse_bits3(field(line, "pos"));

        let got = tile_clip(&shape, xt, yt, zt, &a, &b);
        assert_eq!(got.is_hit(), want_hit, "clip 是否命中: {line}");
        if want_hit {
            assert_eq!(got.f, want_face, "face: {line}");
            assert_eq!(vec_bits(&got.pos), vec_bits(&want_pos), "pos: {line}");
            assert_eq!((got.x, got.y, got.z), (xt, yt, zt), "方块坐标: {line}");
            hits += 1;
            faces.insert(want_face);
        } else {
            misses += 1;
        }
    }
    assert!(hits > 300, "命中用例太少: {hits}");
    assert!(misses > 50, "未命中用例太少: {misses}");
    // 六个面都要覆盖
    for f in 0..=5 {
        assert!(faces.contains(&f), "face={f} 未被覆盖");
    }
}

#[test]
fn golden_stair_clip_matches_cpp() {
    let json = read_golden("collision/clip.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"a\": ") && l.contains("\"data\": "))
        .collect();
    assert!(!lines.is_empty(), "stair clip golden 为空");

    let mut hits = 0;
    for line in lines {
        let a = parse_bits3(field(line, "a"));
        let b = parse_bits3(field(line, "b"));
        let data = field_i32(line, "data");
        let want_hit = field_i32(line, "hit") == 1;
        let want_face = field_i32(line, "face");
        let want_pos = parse_bits3(field(line, "pos"));

        let mut world = DynWorld::new();
        world.set(0, 0, 0, 53, data);

        let got = stair_clip(&world, 0, 0, 0, &a, &b);
        assert_eq!(got.is_hit(), want_hit, "stair clip 命中: {line}");
        if want_hit {
            assert_eq!(got.f, want_face, "stair face: {line}");
            assert_eq!(vec_bits(&got.pos), vec_bits(&want_pos), "stair pos: {line}");
            hits += 1;
        }
    }
    assert!(hits > 100, "楼梯命中用例太少: {hits}");
}

/// `containsX` 判的是 y/z 而非 x——写成 x 会让越界射线被误接受。
#[test]
fn tile_clip_rejects_out_of_face_intersections() {
    let shape = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);

    // 射线穿过 x0 平面时 y 已在盒外 → 该面候选必须被否决
    let a = Vec3::new(-1.0, -0.5, 0.5);
    let b = Vec3::new(2.0, 0.5, 0.5);
    let hit = tile_clip(&shape, 0, 0, 0, &a, &b);
    assert!(hit.is_hit(), "应命中某个面");
    assert_ne!(hit.f, 4, "穿过 x0 平面时 y 越界，不应判为 x0 面");
}

/// 多面等距时取**第一个**（xh0，face=4）——因为源用 `<` 而非 `<=`。
///
/// 注意与 `face` 的赋值顺序区分：那 6 行 `if (closest == &xh0) face = 4;` 是
/// **后者覆盖前者**，但只有「最近点」那一个下标能匹配，故覆盖顺序实际不影响结果。
#[test]
fn tile_clip_face_override_order() {
    let shape = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    // 从对角穿过：xh0 / yh0 / zh0 交于同一点 (0,0,0)，距离完全相同
    let a = Vec3::new(-1.0, -1.0, -1.0);
    let b = Vec3::new(2.0, 2.0, 2.0);
    let hit = tile_clip(&shape, 0, 0, 0, &a, &b);
    assert!(hit.is_hit());
    // 源：closest 初始 NULL ⇒ 第一个候选 xh0 直接入选；
    // 后续 distanceToSqr 严格 < 才替换，等距不替换 ⇒ xh0(face=4) 保留。
    assert_eq!(hit.f, 4, "对角等距时第一个候选 xh0 胜出");
}

/// 反向对角：从 (2,2,2) 射向 (-1,-1,-1)，应命中 x1/y1/z1 中的第一个。
#[test]
fn tile_clip_reverse_diagonal() {
    let shape = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    let a = Vec3::new(2.0, 2.0, 2.0);
    let b = Vec3::new(-1.0, -1.0, -1.0);
    let hit = tile_clip(&shape, 0, 0, 0, &a, &b);
    assert!(hit.is_hit());
    assert_eq!(hit.f, 5, "反向对角应命中 xh1(face=5)");
}

/// 完全不相交时返回 NO_HIT。
#[test]
fn tile_clip_miss_returns_no_hit() {
    let shape = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    let a = Vec3::new(5.0, 5.0, 5.0);
    let b = Vec3::new(6.0, 6.0, 6.0);
    let hit = tile_clip(&shape, 0, 0, 0, &a, &b);
    assert!(!hit.is_hit());
}

/// 子形状（下半砖）只在下半部分命中。
#[test]
fn tile_clip_respects_sub_shape() {
    let shape = AABB::new(0.0, 0.0, 0.0, 1.0, 0.5, 1.0);
    // 从上方射向 y=0.75（在下半砖之上）→ 不命中
    let a = Vec3::new(0.5, 2.0, 0.5);
    let b = Vec3::new(0.5, 0.75, 0.5);
    let hit = tile_clip(&shape, 0, 0, 0, &a, &b);
    assert!(!hit.is_hit(), "射线止于子形状之上，不应命中");

    // 射向 y=0.25 → 命中 y1 面（face=1）
    let b = Vec3::new(0.5, 0.25, 0.5);
    let hit = tile_clip(&shape, 0, 0, 0, &a, &b);
    assert!(hit.is_hit(), "应命中下半砖顶面");
    assert_eq!(hit.f, 1, "应命中 y1 面");
}
