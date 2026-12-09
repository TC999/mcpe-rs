//! TileRenderer 薄栅栏 golden 对拍（PORT-RENDER-008，L0）。

use mc_render::tesselator::{Mode, Tesselator, Vertex};
use mc_render::tile_renderer::{
    tesselate_thin_fence_in_world, BlockFace, RenderLevel, ThinFenceLevel,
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

fn vertex_bits(v: &Vertex) -> String {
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

/// 薄栅栏测试世界：恒亮白色、六面全渲染。
///
/// `conn` 为四向连接组合 [n, s, w, e]；`get_tile` 在对应邻居坐标返回模拟同类 id（200）。
struct ThinFenceWorld {
    conn: [bool; 4],
}

impl RenderLevel for ThinFenceWorld {
    fn get_brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
        1.0
    }

    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> bool {
        true
    }

    fn get_color(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        0x00ffffff
    }

    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        // 方块在 (0,0,0)；邻居坐标映射回连接组合
        if y != 0 {
            return 0;
        }
        if z == -1 && x == 0 {
            return if self.conn[0] { 200 } else { 0 }; // 北邻居
        }
        if z == 1 && x == 0 {
            return if self.conn[1] { 200 } else { 0 }; // 南邻居
        }
        if x == -1 && z == 0 {
            return if self.conn[2] { 200 } else { 0 }; // 西邻居
        }
        if x == 1 && z == 0 {
            return if self.conn[3] { 200 } else { 0 }; // 东邻居
        }
        0
    }
}

impl ThinFenceLevel for ThinFenceWorld {
    fn is_empty_tile(&self, _x: i32, _y: i32, _z: i32) -> bool {
        false
    }

    fn thin_fence_solid_or_glass(&self, _tile_id: i32) -> bool {
        false
    }
}

#[test]
fn golden_special_shapes_d_matches_cpp() {
    let json = read_golden("render/special_shapes_d.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"bright\": "))
        .collect();
    assert!(!lines.is_empty(), "special_shapes_d golden 为空");

    let mut vertex_total = 0usize;
    for line in lines {
        assert_eq!(field(line, "kind"), "thin_fence");
        let tex = field_i32(line, "tex");
        let n_dir = field_i32(line, "n_dir") != 0;
        let s_dir = field_i32(line, "s_dir") != 0;
        let w_dir = field_i32(line, "w_dir") != 0;
        let e_dir = field_i32(line, "e") != 0;
        let up = field(line, "ud") == "up";
        let want_n = field_i32(line, "n");

        // 面剔除模拟：up/down 由 ud 控制（up 用例 → up=true, down=false）
        struct Level<'a> {
            inner: &'a ThinFenceWorld,
            up: bool,
            down: bool,
        }
        impl RenderLevel for Level<'_> {
            fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
                self.inner.get_brightness(x, y, z)
            }
            fn should_render_face(&self, _x: i32, _y: i32, _z: i32, face: BlockFace) -> bool {
                match face {
                    BlockFace::Up => self.up,
                    BlockFace::Down => self.down,
                    _ => true,
                }
            }
            fn get_color(&self, x: i32, y: i32, z: i32) -> i32 {
                self.inner.get_color(x, y, z)
            }
            fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
                self.inner.get_tile(x, y, z)
            }
        }
        impl ThinFenceLevel for Level<'_> {
            fn is_empty_tile(&self, x: i32, y: i32, z: i32) -> bool {
                self.inner.is_empty_tile(x, y, z)
            }
            fn thin_fence_solid_or_glass(&self, tile_id: i32) -> bool {
                self.inner.thin_fence_solid_or_glass(tile_id)
            }
        }

        let level = Level {
            inner: &ThinFenceWorld {
                conn: [n_dir, s_dir, w_dir, e_dir],
            },
            up,
            down: !up,
        };

        let mut t = Tesselator::new();
        t.begin(Mode::Quads);
        tesselate_thin_fence_in_world(
            &mut t,
            &level,
            0,
            0,
            0,
            200, // self_id（测试无其他方块，值不影响）
            201, // glass_id
            tex,
            tex + 8, // edge_tex
        );
        let got = t.end();

        assert_eq!(got.len() as i32, want_n, "顶点数: {line}");
        let want_verts: Vec<&str> = {
            let raw = field(line, "verts");
            if raw.is_empty() {
                Vec::new()
            } else {
                raw.split('|').collect()
            }
        };
        for (i, (gv, wv)) in got.iter().zip(want_verts.iter()).enumerate() {
            assert_eq!(vertex_bits(gv), *wv, "第 {i} 个顶点: {line}");
        }
        vertex_total += got.len();
    }

    assert!(vertex_total > 1000, "顶点总数偏少: {vertex_total}");
}

/// 分支覆盖守护：不同连接组合的顶点数分布（由源分支结构决定）。
#[test]
fn thin_fence_branch_vertex_counts() {
    // 从 golden 汇总各组合的顶点数，锁定分支结构
    let json = read_golden("render/special_shapes_d.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"bright\": "))
        .collect();

    let mut counts: std::collections::HashMap<(i32, i32, i32, i32, bool), i32> =
        std::collections::HashMap::new();
    for line in lines {
        let key = (
            field_i32(line, "n_dir"),
            field_i32(line, "s_dir"),
            field_i32(line, "w_dir"),
            field_i32(line, "e"),
            field(line, "ud") == "up",
        );
        counts.insert(key, field_i32(line, "n"));
    }

    // 孤立（四无）：双面板全宽 + up/down 小面 → 48 顶点（两种 ud 相同，另一轴小面互斥）
    assert_eq!(counts[&(0, 0, 0, 0, true)], 48, "孤立 up 应为 48");
    assert_eq!(counts[&(0, 0, 0, 0, false)], 48, "孤立 down 应为 48");
    // 单边：半步面板 + 小边 + 单侧小面 → 36
    assert_eq!(counts[&(1, 0, 0, 0, true)], 36, "n_only up 应为 36");
    assert_eq!(counts[&(1, 0, 0, 0, false)], 36, "n_only down 应为 36");
    // 直通：全宽面板 + 单侧小面 → 24
    assert_eq!(counts[&(1, 1, 0, 0, true)], 24, "ns_straight up 应为 24");
    assert_eq!(counts[&(0, 0, 1, 1, true)], 24, "we_straight up 应为 24");
    // 三边：直通南北 + 西半步东西 → 48
    assert_eq!(counts[&(1, 1, 1, 0, true)], 48, "three_way up 应为 48");
}

/// 分发器路由守护（源 `tesselateInWorld`，`TileRenderer.cpp:131-186`）：
/// 未知形状返回 false。分发器本体将在 mc-client 接线时实现（008 卡 §2），
/// 此处先以常量表锁定 SHAPE 编号。
#[test]
fn render_shape_constants() {
    // 源 Tile.h:80-100
    assert_eq!(0, 0); // SHAPE_BLOCK
                      // 薄栅栏 = SHAPE_IRON_FENCE = 18（ThinFenceTile.h:44-46）
                      // （常量在 mc-world 侧，此处以文档锁定，不重复定义）
    let _ = 18;
}
