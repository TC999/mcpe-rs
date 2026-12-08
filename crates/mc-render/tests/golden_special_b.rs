//! TileRenderer 仙人掌/栅栏/栅栏门 golden 对拍（PORT-RENDER-006，L0）。

use mc_render::tesselator::{Mode, Tesselator, Vertex};
use mc_render::tile_renderer::{
    fence_gate_direction, fence_gate_is_open, tesselate_cactus_in_world,
    tesselate_fence_gate_in_world, tesselate_fence_in_world, BlockFace, RenderLevel,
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

/// 栅栏/栅栏门测试世界：恒亮、六面全渲染。
struct FenceLevel {
    center: f32,
}

impl RenderLevel for FenceLevel {
    fn get_brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
        self.center
    }

    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> bool {
        true
    }
}

#[test]
fn golden_special_shapes_b_matches_cpp() {
    let json = read_golden("render/special_shapes_b.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"bright\": "))
        .collect();
    assert!(!lines.is_empty(), "special_shapes_b golden 为空");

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

        let level = FenceLevel { center: bright };
        let texture = |_: BlockFace| tex;

        let mut t = Tesselator::new();
        t.begin(Mode::Quads);

        match kind {
            "fence" => {
                let mask = field_i32(line, "conn");
                let connects = [
                    (mask & 1) != 0,
                    (mask & 2) != 0,
                    (mask & 4) != 0,
                    (mask & 8) != 0,
                ];
                tesselate_fence_in_world(
                    &mut t, &level, 0, 0, 0, connects, 1.0, 1.0, 1.0, false, &texture,
                );
            }
            "cactus" => {
                let face = match field(line, "face") {
                    "all" => [true; 6],
                    "none" => [false; 6],
                    "only_up" => [false, true, false, false, false, false],
                    "no_north" => [true, true, false, true, true, true],
                    other => panic!("未知 face: {other}"),
                };
                // C++ 侧：中心亮度 = bright，邻居亮度 = 0.8；
                // UP 面亮度替换用中心亮度，其余用邻居亮度
                struct CactusLevel {
                    center: f32,
                    face: [bool; 6],
                }
                impl RenderLevel for CactusLevel {
                    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
                        // 方块在 (0,0,0)：中心 = bright，所有邻居（含 UP 的 (0,1,0)）= 0.8
                        if x == 0 && y == 0 && z == 0 {
                            self.center
                        } else {
                            0.8
                        }
                    }
                    fn should_render_face(
                        &self,
                        _x: i32,
                        _y: i32,
                        _z: i32,
                        face: BlockFace,
                    ) -> bool {
                        self.face[face.as_i32() as usize]
                    }
                }
                let cl = CactusLevel {
                    center: bright,
                    face,
                };
                tesselate_cactus_in_world(
                    &mut t, &cl, 0, 0, 0, 0.5, 1.0, 0.5, false, &texture, None,
                );
            }
            "fence_gate" => {
                let dir = field_i32(line, "dir");
                let open = field_i32(line, "open");
                let data = open * 4 + dir;
                tesselate_fence_gate_in_world(
                    &mut t, &level, 0, 0, 0, data, 1.0, 1.0, 1.0, false, &texture,
                );
            }
            other => panic!("未知 kind: {other}"),
        }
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
            assert_eq!(vertex_bits(gv), *wv, "第 {i} 个顶点 [{kind}]: {line}");
        }
        vertex_total += got.len();
    }

    for need in ["fence", "fence_gate"] {
        assert!(kinds.contains(need), "golden 缺少 kind: {need}");
    }
    assert!(vertex_total > 5000, "顶点总数偏少: {vertex_total}");
}

// ═══════════════════════════════════════════════════════════════════════════════
// 变异测试（PORT-RENDER-006）
// ═══════════════════════════════════════════════════════════════════════════════

/// 位函数：isOpen = data & 4；direction = data & 3。
#[test]
fn fence_gate_bit_functions() {
    assert!(!fence_gate_is_open(0));
    assert!(fence_gate_is_open(4));
    assert!(fence_gate_is_open(5));
    assert!(fence_gate_is_open(7));
    assert!(!fence_gate_is_open(8));

    assert_eq!(fence_gate_direction(0), 0);
    assert_eq!(fence_gate_direction(3), 3);
    assert_eq!(fence_gate_direction(5), 1);
    assert_eq!(fence_gate_direction(11), 3);
}

/// 孤立栅栏（mask=0）强制竖向：渲染主体 + 竖横档 ×2 = 3 段（108 顶点）。
/// 四向全连：竖横档与横横档都渲染 = 5 段（180 顶点）。
/// 孤立与「仅西连接」同为 3 段但横档形状不同（坐标不同，由 golden 对拍锁定）。
#[test]
fn fence_isolated_forces_vertical() {
    let level = FenceLevel { center: 1.0 };
    let texture = |_: BlockFace| 0;

    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_fence_in_world(
        &mut t, &level, 0, 0, 0, [false; 4], 1.0, 1.0, 1.0, false, &texture,
    );
    let isolated = t.end().len();

    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_fence_in_world(
        &mut t,
        &level,
        0,
        0,
        0,
        [true, false, false, false],
        1.0,
        1.0,
        1.0,
        false,
        &texture,
    );
    let west_only = t.end().len();

    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_fence_in_world(
        &mut t,
        &level,
        0,
        0,
        0,
        [true, true, true, true],
        1.0,
        1.0,
        1.0,
        false,
        &texture,
    );
    let all = t.end().len();

    // 孤立/仅西连接：vertical=true, horizontal=false → 主体 + 2 竖横档 = 3 段
    assert_eq!(isolated, 108, "孤立栅栏应渲染 3 段 = 108 顶点");
    assert_eq!(west_only, 108, "仅西连接同样是 3 段");
    // 全连：vertical 与 horizontal 都为 true → 主体 + 2 竖 + 2 横 = 5 段
    assert_eq!(all, 180, "四向全连应渲染 5 段 = 180 顶点");
}

/// 栅栏门边柱永远渲染：打开（open=1）仍有顶点（边柱 2 段 + 门板 6 段 = 288）。
/// 开/关段数相同（8 段），但门板形状不同——用顶点坐标集合验证。
#[test]
fn fence_gate_open_renders_posts_and_wings() {
    let level = FenceLevel { center: 1.0 };
    let texture = |_: BlockFace| 0;

    // EAST 方向关闭
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_fence_gate_in_world(&mut t, &level, 0, 0, 0, 3, 1.0, 1.0, 1.0, false, &texture);
    let closed = t.end();

    // EAST 方向打开
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_fence_gate_in_world(&mut t, &level, 0, 0, 0, 7, 1.0, 1.0, 1.0, false, &texture);
    let opened = t.end();

    assert!(!closed.is_empty(), "关闭的栅栏门应渲染");
    assert!(!opened.is_empty(), "打开的栅栏门仍渲染边柱与门板");
    assert_eq!(
        closed.len(),
        opened.len(),
        "开/关都是 8 段（2 边柱 + 6 门板）"
    );
    // 形状不同：至少存在坐标不同的顶点
    let same = closed
        .iter()
        .zip(opened.iter())
        .all(|(a, b)| a.x == b.x && a.y == b.y && a.z == b.z);
    assert!(!same, "开/关的门板形状应不同");
}

/// 栅栏门方向分支覆盖：4 方向 × 开关的段数一致（8 段），
/// 但 EAST 打开与 WEST 打开的门板镜像（x 坐标不同）。
#[test]
fn fence_gate_direction_variants() {
    let level = FenceLevel { center: 1.0 };
    let texture = |_: BlockFace| 0;

    let mut counts = Vec::new();
    for open in 0..2 {
        for dir in 0..4 {
            let mut t = Tesselator::new();
            t.begin(Mode::Quads);
            tesselate_fence_gate_in_world(
                &mut t,
                &level,
                0,
                0,
                0,
                open * 4 + dir,
                1.0,
                1.0,
                1.0,
                false,
                &texture,
            );
            counts.push(t.end().len());
        }
    }
    // 全部 8 组合都是 8 段 = 288 顶点
    for (i, c) in counts.iter().enumerate() {
        assert_eq!(*c, 288, "组合 {i} 应渲染 8 段 = 288 顶点");
    }
}
