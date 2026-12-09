//! TileRenderer 楼梯/门/床 golden 对拍（PORT-RENDER-007，L0）。

use mc_render::tile_renderer::{
    bed_direction, bed_is_head_piece, door_set_shape, tesselate_bed_in_world,
    tesselate_door_in_world, tesselate_stairs_in_world, BlockFace, RenderLevel, StairsLevel,
};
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

fn vertex_bits(v: &mc_render::tesselator::Vertex) -> String {
    format!(
        "{}:{}:{}:{}:{}:{:08x}",
        bits(v.x),
        bits(v.y),
        bits(v.z),
        bits(v.u),
        bits(v.v),
        v.color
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

/// 楼梯测试世界（源 SHLevel）。
struct StairsWorld {
    center: f32,
    cells: std::collections::HashMap<(i32, i32, i32), (i32, i32)>,
}

impl RenderLevel for StairsWorld {
    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        if x == 0 && y == 0 && z == 0 {
            self.center
        } else {
            0.9
        }
    }

    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> bool {
        true
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        self.cells.get(&(x, y, z)).map(|c| c.1).unwrap_or(0)
    }
}

impl StairsLevel for StairsWorld {
    fn get_tile_and_data(&self, x: i32, y: i32, z: i32) -> (i32, i32) {
        *self.cells.get(&(x, y, z)).unwrap_or(&(0, 0))
    }

    fn render_shape_of(&self, tile_id: i32) -> i32 {
        // 测试约定：id 100 = 楼梯（SHAPE_STAIRS = 10）
        if tile_id == 100 {
            10
        } else {
            0
        }
    }
}

/// 门/床测试世界：中心 bright、邻居 0.9。
struct DoorBedLevel {
    center: f32,
}

impl RenderLevel for DoorBedLevel {
    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        if x == 0 && y == 0 && z == 0 {
            self.center
        } else {
            0.9
        }
    }

    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> bool {
        true
    }
}

#[test]
fn golden_special_shapes_c_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/special_shapes_c.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"bright\": "))
        .collect();
    assert!(!lines.is_empty(), "special_shapes_c golden 为空");

    let mut vertex_total = 0usize;
    let mut kinds = std::collections::HashSet::new();
    for line in lines {
        let kind = field(line, "kind");
        kinds.insert(kind.to_string());
        let bright = match field(line, "bright") {
            "one" => 1.0f32,
            "half" => 0.5,
            other => panic!("未知亮度: {other}"),
        };
        let tex = field_i32(line, "tex");
        let want_n = field_i32(line, "n");

        let mut t = mc_render::tesselator::Tesselator::new();
        t.begin(mc_render::tesselator::Mode::Quads);

        match kind {
            "stairs" => {
                let scene = field(line, "scene");
                let mut world = StairsWorld {
                    center: bright,
                    cells: std::collections::HashMap::new(),
                };
                // 场景重建（与 C++ 侧一致）
                let (dir, usd, back_dir, back_usd, back_is_stairs, lock_dir, has_lock) =
                    parse_scene(scene);
                let data = dir + usd;
                world.cells.insert((0, 0, 0), (100, data));
                if back_is_stairs {
                    let bx = if dir == 0 {
                        1
                    } else if dir == 1 {
                        -1
                    } else {
                        0
                    };
                    let bz = if dir == 2 {
                        1
                    } else if dir == 3 {
                        -1
                    } else {
                        0
                    };
                    world.cells.insert((bx, 0, bz), (100, back_dir + back_usd));
                }
                if has_lock {
                    let lock_data = dir + usd;
                    if dir == 0 {
                        world
                            .cells
                            .insert((0, 0, if lock_dir == 3 { 1 } else { -1 }), (100, lock_data));
                    } else if dir == 2 {
                        world
                            .cells
                            .insert((if lock_dir == 1 { -1 } else { 1 }, 0, 0), (100, lock_data));
                    }
                }
                let texture = |_: BlockFace| tex;
                tesselate_stairs_in_world(&mut t, &world, 0, 0, 0, 1.0, 1.0, 1.0, false, &texture);
            }
            "door" => {
                let combo = field_i32(line, "combo");
                let upper = field_i32(line, "upper");
                let dir = combo & 3;
                let open = (combo >> 2) & 1;
                let hinge = (combo >> 1) & 1;
                let composite = dir | (open << 2) | (upper << 3) | (hinge << 4);
                let level = DoorBedLevel { center: bright };
                let params = door_set_shape(composite);
                tesselate_door_in_world(&mut t, &level, 0, 0, 0, &params, tex, composite, 0);
            }
            "bed" => {
                let dir = field_i32(line, "dir");
                let head = field_i32(line, "head");
                let data = dir | (head << 3);
                let level = DoorBedLevel { center: bright };
                let texture = |_: BlockFace| tex;
                // 床形状：yy1 = 9/16
                let params =
                    mc_render::tile_renderer::FaceParams::new(0.0, 0.0, 0.0, 1.0, 9.0 / 16.0, 1.0);
                tesselate_bed_in_world(&mut t, &level, 0, 0, 0, &params, data, false, &texture);
            }
            other => panic!("未知 kind: {other}"),
        }
        let got = t.end();

        assert_eq!(got.len() as i32, want_n, "顶点数 [{kind}]: {line}");
        let want_verts: Vec<&str> = {
            let raw = field(line, "verts");
            if raw.is_empty() {
                Vec::new()
            } else {
                raw.split('|').collect()
            }
        };
        for (i, (gv, wv)) in got.iter().zip(want_verts.iter()).enumerate() {
            assert_eq!(vertex_bits(gv), *wv, "第 {i} 个顶点 [{kind}]: {line}");
        }
        vertex_total += got.len();
    }

    for need in ["stairs", "door", "bed"] {
        assert!(kinds.contains(need), "golden 缺少 kind: {need}");
    }
    assert!(vertex_total > 5000, "顶点总数偏少: {vertex_total}");
}

/// 场景名 → 参数（与 C++ stair_cases 表一致）。
fn parse_scene(name: &str) -> (i32, i32, i32, i32, bool, i32, bool) {
    match name {
        "plain_east" => (0, 0, -1, 0, false, -1, false),
        "plain_west" => (1, 0, -1, 0, false, -1, false),
        "plain_south" => (2, 0, -1, 0, false, -1, false),
        "plain_north" => (3, 0, -1, 0, false, -1, false),
        "upsd_east" => (0, 4, -1, 0, false, -1, false),
        "back_north" => (0, 0, 3, 0, true, -1, false),
        "back_south" => (0, 0, 2, 0, true, -1, false),
        "back_south_lock" => (0, 0, 2, 0, true, 2, true),
        "back_north_lock" => (0, 0, 3, 0, true, 3, true),
        "back_east_west" => (1, 0, 0, 0, true, -1, false),
        other => panic!("未知场景: {other}"),
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// 变异测试（PORT-RENDER-007）
// ═══════════════════════════════════════════════════════════════════════════════

/// 位函数：UPSIDEDOWN_BIT=4、HEAD_PIECE=0x8、门方向掩码。
#[test]
fn bit_functions() {
    use mc_render::tile_renderer::{stair, BED_HEAD_PIECE_DATA};
    assert_eq!(stair::UPSIDEDOWN_BIT, 4);
    assert_eq!(BED_HEAD_PIECE_DATA, 8);

    // door_set_shape：dir=0 关闭 → (0,0,0,r,1,1)（xx1 = r）
    let p = door_set_shape(0);
    assert_eq!(p.xx1, 3.0 / 16.0);
    assert_eq!(p.yy1, 1.0);
    // dir=0 开启无铰链 → (0,0,0,1,1,r)（zz1 = r）
    let p = door_set_shape(4);
    assert_eq!(p.zz1, 3.0 / 16.0);
    assert_eq!(p.xx1, 1.0);
    // dir=1 开启无铰链 → (1-r,0,0,1,1,1)
    let p = door_set_shape(5);
    assert_eq!(p.xx0, 1.0 - 3.0 / 16.0);
    assert_eq!(p.zz0, 0.0);
}

/// 床头判定与方向提取。
#[test]
fn bed_bit_functions() {
    assert!(!bed_is_head_piece(0));
    assert!(bed_is_head_piece(8));
    assert!(bed_is_head_piece(11));
    assert_eq!(bed_direction(0), 0);
    assert_eq!(bed_direction(11), 3);
}
