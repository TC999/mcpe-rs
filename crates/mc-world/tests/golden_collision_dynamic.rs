//! 动态碰撞形状 golden 对拍（PORT-WORLD-018，L1）。
//!
//! `tests/golden/collision/dynamic.json` 由 C++ 侧按源逐行复刻生成。
//! 覆盖 6 类方块 × data 0..15 × 16 种邻居组合，以及 ThinFenceTile 的双段形状。

use mc_world::collision::{
    add_aabbs_dynamic, get_cubes_dynamic, is_cube_shaped, tile_aabb_dynamic, CollisionLevel,
};
use mc_world::phys::AABB;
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

fn box_bits(b: &AABB) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        bits(b.x0),
        bits(b.y0),
        bits(b.z0),
        bits(b.x1),
        bits(b.y1),
        bits(b.z1)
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

/// 与 C++ 侧 DynWorld 对应的邻居场景表。
fn neighbor_ids(name: &str) -> (u8, u8, u8, u8) {
    match name {
        "none" => (0, 0, 0, 0),
        "all_fence" => (85, 85, 85, 85),
        "gate" => (107, 107, 107, 107),
        "stone" => (1, 1, 1, 1),
        "glass" => (20, 20, 20, 20),
        "ns_only" => (85, 85, 0, 0),
        "we_only" => (0, 0, 85, 85),
        "n_only" => (85, 0, 0, 0),
        "s_only" => (0, 85, 0, 0),
        "w_only" => (0, 0, 85, 0),
        "e_only" => (0, 0, 0, 85),
        "mixed1" => (1, 85, 0, 107),
        "mixed2" => (85, 0, 1, 0),
        "water" => (8, 8, 8, 8),
        "leaves" => (18, 18, 18, 18),
        "flower" => (37, 37, 37, 37),
        other => panic!("未知邻居场景: {other}"),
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
fn golden_dynamic_shapes_match_cpp() {
    let json = read_golden("collision/dynamic.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"box\": ") && l.contains("\"neigh\": "))
        .collect();
    assert!(!lines.is_empty(), "golden 为空");

    let mut with_box = 0;
    let mut without_box = 0;
    for line in lines {
        let id = field_i32(line, "id") as u8;
        let data = field_i32(line, "data");
        let neigh = field(line, "neigh");
        let want = field(line, "box");
        let (n, s, w, e) = neighbor_ids(neigh);

        let mut world = DynWorld::new();
        world.set(0, 0, 0, id, data);
        world.set(0, 0, -1, n, 0);
        world.set(0, 0, 1, s, 0);
        world.set(-1, 0, 0, w, 0);
        world.set(1, 0, 0, e, 0);

        let got = tile_aabb_dynamic(id, data, &world, 0, 0, 0);
        if want == "null" {
            assert!(
                got.is_none(),
                "id={id} data={data} neigh={neigh} 应无碰撞箱，实际 {got:?}"
            );
            without_box += 1;
        } else {
            let b = got.unwrap_or_else(|| panic!("id={id} data={data} neigh={neigh} 应有碰撞箱"));
            assert_eq!(box_bits(&b), want, "id={id} data={data} neigh={neigh}");
            with_box += 1;
        }
    }
    assert!(with_box > 1000, "有碰撞箱的用例太少: {with_box}");
    assert!(without_box > 100, "无碰撞箱的用例太少: {without_box}");
}

#[test]
fn golden_thin_fence_segments_match_cpp() {
    let json = read_golden("collision/dynamic.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"count\": "))
        .collect();
    assert!(!lines.is_empty(), "thin_fence golden 为空");

    for line in lines {
        let neigh = field(line, "neigh");
        let want_count = field_i32(line, "count") as usize;
        let want_segs = field(line, "segs");
        let (n, s, w, e) = neighbor_ids(neigh);

        let mut world = DynWorld::new();
        world.set(0, 0, 0, 102, 0);
        world.set(0, 0, -1, n, 0);
        world.set(0, 0, 1, s, 0);
        world.set(-1, 0, 0, w, 0);
        world.set(1, 0, 0, e, 0);

        let query = AABB::new(-1.0, -1.0, -1.0, 2.0, 2.0, 2.0);
        let mut out = Vec::new();
        add_aabbs_dynamic(102, &world, 0, 0, 0, &query, &mut out);

        assert_eq!(out.len(), want_count, "neigh={neigh} 的段数");
        let joined: Vec<String> = out.iter().map(box_bits).collect();
        assert_eq!(joined.join("|"), want_segs, "neigh={neigh} 的段形状与顺序");
    }
}

/// 孤立玻璃板（四邻都不连接）必须是**十字形 = 2 段**。
#[test]
fn isolated_thin_fence_is_cross_shaped() {
    let mut world = DynWorld::new();
    world.set(0, 0, 0, 102, 0);

    let query = AABB::new(-1.0, -1.0, -1.0, 2.0, 2.0, 2.0);
    let mut out = Vec::new();
    add_aabbs_dynamic(102, &world, 0, 0, 0, &query, &mut out);

    assert_eq!(out.len(), 2, "孤立玻璃板必须产出 2 段（十字形）");
    assert!((out[0].z1 - out[0].z0) < 0.5, "第一段应是 z 方向薄板");
    assert!((out[1].x1 - out[1].x0) < 0.5, "第二段应是 x 方向薄板");
}

/// 四邻全是实心方块时，玻璃板两段都变成整格。
#[test]
fn thin_fence_with_all_neighbors_spans_full() {
    let mut world = DynWorld::new();
    world.set(0, 0, 0, 102, 0);
    for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
        world.set(dx, 0, dz, 1, 0);
    }

    let query = AABB::new(-1.0, -1.0, -1.0, 2.0, 2.0, 2.0);
    let mut out = Vec::new();
    add_aabbs_dynamic(102, &world, 0, 0, 0, &query, &mut out);

    assert_eq!(out.len(), 2);
    assert_eq!((out[0].x0, out[0].x1), (0.0, 1.0));
    assert_eq!((out[1].z0, out[1].z1), (0.0, 1.0));
}

/// 栅栏与栅栏门的 y1 = y + 1.5f 超出本格——这正是 PORT-WORLD-017 7.3 里
/// getCubes 的 y0 - 1 存在的理由。这里终于能验证它。
#[test]
fn fence_and_gate_extend_beyond_their_cell() {
    let mut world = DynWorld::new();
    world.set(0, 0, 0, 85, 0);
    let b = tile_aabb_dynamic(85, 0, &world, 0, 0, 0).expect("栅栏应有碰撞箱");
    assert_eq!(b.y1, 1.5, "栅栏 y1 = y + 1.5f");

    world.set(0, 0, 0, 107, 0);
    let b = tile_aabb_dynamic(107, 0, &world, 0, 0, 0).expect("栅栏门应有碰撞箱");
    assert_eq!(b.y1, 1.5, "栅栏门 y1 = y + 1.5f");
}

/// 栅栏门开门（data & 4）时无碰撞箱。
#[test]
fn open_fence_gate_has_no_collision() {
    let mut world = DynWorld::new();
    world.set(0, 0, 0, 107, 4);
    assert!(tile_aabb_dynamic(107, 4, &world, 0, 0, 0).is_none());
    world.set(0, 0, 0, 107, 0);
    assert!(tile_aabb_dynamic(107, 0, &world, 0, 0, 0).is_some());
}

/// 半砖（44）的 TOP_SLOT_BIT = 8 决定上半还是下半。
#[test]
fn half_slab_respects_top_slot_bit() {
    let mut world = DynWorld::new();
    world.set(0, 0, 0, 44, 0);
    let lower = tile_aabb_dynamic(44, 0, &world, 0, 0, 0).expect("半砖");
    assert_eq!((lower.y0, lower.y1), (0.0, 0.5), "无 bit8 时是下半砖");

    world.set(0, 0, 0, 44, 8);
    let upper = tile_aabb_dynamic(44, 8, &world, 0, 0, 0).expect("半砖");
    assert_eq!((upper.y0, upper.y1), (0.5, 1.0), "有 bit8 时是上半砖");
}

/// is_cube_shaped 表：15 个类覆写为 false。
#[test]
fn is_cube_shaped_table() {
    for id in [
        30u8, 37, 38, 50, 51, 53, 60, 63, 65, 67, 68, 78, 81, 83, 85, 102, 107,
    ] {
        assert!(!is_cube_shaped(id), "id={id} 应 isCubeShaped=false");
    }
    for id in [108u8, 109, 114, 128, 156] {
        assert!(!is_cube_shaped(id), "楼梯 id={id} 应 isCubeShaped=false");
    }
    for id in [1u8, 2, 3, 17, 18, 20, 45, 49] {
        assert!(is_cube_shaped(id), "id={id} 应 isCubeShaped=true（默认）");
    }
}

/// get_cubes_dynamic 能扫到 y1 > y+1 的栅栏——这是 y0-1 的实战验证。
#[test]
fn get_cubes_dynamic_finds_tall_fence_from_below() {
    let mut world = DynWorld::new();
    world.set(0, 9, 0, 85, 0);

    let query = AABB::new(0.2, 10.0, 0.2, 0.8, 11.0, 0.8);
    let mut out = Vec::new();
    get_cubes_dynamic(&world, &query, &mut out);

    assert_eq!(out.len(), 1, "超高栅栏必须从 y0-1 扫到");
    assert_eq!(out[0].y0, 9.0);
    assert_eq!(out[0].y1, 10.5);
}
