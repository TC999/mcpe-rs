//! 阶梯与门形状 golden 对拍（PORT-WORLD-019，L1）。
//!
//! `tests/golden/collision/stairs.json` 由 C++ 侧按源逐行复刻生成。

use mc_world::collision::{door_aabb, door_composite_data, stair_aabbs, CollisionLevel};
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

/// C++ 侧邻居场景名 → (id, data)。
fn scenario(name: &str) -> (u8, i32) {
    match name {
        "none" => (0, 0),
        "stair_up" => (53, 0),
        "stair_down" => (53, 4),
        "stair_w" => (53, 1),
        "stair_s" => (53, 2),
        "stair_n" => (53, 3),
        "stone" => (1, 0),
        other => panic!("未知场景: {other}"),
    }
}

#[test]
fn golden_stairs_match_cpp() {
    let json = read_golden("collision/stairs.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"check_inner\": "))
        .collect();
    assert!(!lines.is_empty(), "stairs golden 为空");

    let mut three_seg = 0;
    let mut two_seg = 0;
    for line in lines {
        let id = field_i32(line, "id") as u8;
        let data = field_i32(line, "data");
        let n = scenario(field(line, "n"));
        let s = scenario(field(line, "s"));
        let want_segs = field(line, "segs");
        let want_check = field_i32(line, "check_inner") == 1;

        let mut world = DynWorld::new();
        world.set(0, 0, 0, id, data);
        world.set(0, 0, -1, n.0, n.1);
        world.set(0, 0, 1, s.0, s.1);
        world.set(-1, 0, 0, s.0, s.1);
        world.set(1, 0, 0, n.0, n.1);

        // 查询盒足够大，所有段都被收录
        let query = AABB::new(-1.0, -1.0, -1.0, 2.0, 2.0, 2.0);
        let mut out = Vec::new();
        stair_aabbs(&world, 0, 0, 0, &query, &mut out);

        let got: Vec<String> = out.iter().map(box_bits).collect();
        assert_eq!(
            got.join("|"),
            want_segs,
            "id={id} data={data} n={} s={}",
            field(line, "n"),
            field(line, "s")
        );

        // check_inner 应等于「段数 >= 3」的充要条件之一：
        // 只要 check_inner 为 true 且内角命中，段数就是 3
        if out.len() == 3 {
            three_seg += 1;
            assert!(want_check, "3 段时 check_inner 必须为 true");
        } else {
            two_seg += 1;
        }
    }
    assert!(three_seg > 0, "应覆盖 3 段（含内角）路径");
    assert!(two_seg > 0, "应覆盖 2 段路径");
}

#[test]
fn golden_doors_match_cpp() {
    let json = read_golden("collision/stairs.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"id\": ") && l.contains("lower_box"))
        .collect();
    assert!(!lines.is_empty(), "doors golden 为空");

    for line in lines {
        let id = field_i32(line, "id") as u8;
        let lower_data = field_i32(line, "lower_data");
        let upper_data = field_i32(line, "upper_data");
        let want_lower_cd = field_i32(line, "lower_cd");
        let want_upper_cd = field_i32(line, "upper_cd");
        let want_lower_box = field(line, "lower_box");
        let want_upper_box = field(line, "upper_box");

        let mut world = DynWorld::new();
        world.set(0, 0, 0, id, lower_data);
        world.set(0, 1, 0, id, upper_data);

        assert_eq!(
            door_composite_data(&world, 0, 0, 0),
            want_lower_cd,
            "id={id} lower={lower_data} upper={upper_data} 的 lower composite"
        );
        assert_eq!(
            door_composite_data(&world, 0, 1, 0),
            want_upper_cd,
            "id={id} lower={lower_data} upper={upper_data} 的 upper composite"
        );

        let bl = door_aabb(&world, 0, 0, 0).expect("门应有碰撞箱");
        assert_eq!(
            box_bits(&bl),
            want_lower_box,
            "id={id} data={lower_data} 下格形状"
        );
        let bu = door_aabb(&world, 0, 1, 0).expect("门应有碰撞箱");
        assert_eq!(
            box_bits(&bu),
            want_upper_box,
            "id={id} data={upper_data} 上格形状"
        );
    }
}
