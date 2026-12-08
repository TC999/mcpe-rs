//! TileRenderer 面剔除与 UV golden 对拍（PORT-RENDER-002，L0）。

use mc_render::tesselator::{Mode, Tesselator, Vertex};
use mc_render::tile_renderer::{tesselate_block_in_world, BlockFace, FaceParams, RenderLevel};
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

/// 固定亮度的测试世界。
struct TestLevel {
    center: f32,
    neighbor: [f32; 6],
    render: [bool; 6],
}

impl RenderLevel for TestLevel {
    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        // 与 C++ 侧一致：只有 (0,0,0) 用 center，其余按面取 neighbor
        if (x, y, z) == (0, 0, 0) {
            self.center
        } else {
            // 邻居坐标 → 面索引（与 C++ 侧的 neighborBrightness 对应）
            let idx = if y < 0 {
                0
            } else if y > 0 {
                1
            } else if z < 0 {
                2
            } else if z > 0 {
                3
            } else if x < 0 {
                4
            } else {
                5
            };
            self.neighbor[idx]
        }
    }

    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, face: BlockFace) -> bool {
        self.render[face.as_i32() as usize]
    }
}

fn shape_by_name(name: &str) -> FaceParams {
    match name {
        "full" => FaceParams::FULL,
        "lower_half" => FaceParams::new(0.0, 0.0, 0.0, 1.0, 0.5, 1.0),
        "upper_half" => FaceParams::new(0.0, 0.5, 0.0, 1.0, 1.0, 1.0),
        "cactus" => FaceParams::new(
            1.0 / 16.0,
            0.0,
            1.0 / 16.0,
            15.0 / 16.0,
            15.0 / 16.0,
            15.0 / 16.0,
        ),
        "slab_z" => FaceParams::new(0.0, 0.0, 7.0 / 16.0, 1.0, 1.0, 9.0 / 16.0),
        other => panic!("未知形状: {other}"),
    }
}

fn bright_by_name(name: &str) -> (f32, [f32; 6]) {
    match name {
        "uniform" => (1.0, [1.0; 6]),
        "gradient" => (0.5, [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]),
        "zero" => (0.0, [0.0; 6]),
        other => panic!("未知亮度: {other}"),
    }
}

fn cull_by_name(name: &str) -> ([bool; 6], bool) {
    match name {
        "all_visible" => ([true; 6], false),
        "all_hidden" => ([false; 6], false),
        "no_culling" => ([false; 6], true),
        "only_up" => ([false, true, false, false, false, false], false),
        "only_side" => ([false, false, true, true, true, true], false),
        other => panic!("未知剔除: {other}"),
    }
}

fn color_by_name(name: &str) -> (f32, f32, f32, bool, bool) {
    match name {
        "white" => (1.0, 1.0, 1.0, false, false),
        "gray" => (0.5, 0.5, 0.5, false, false),
        "colorful" => (0.2, 0.6, 0.9, false, false),
        "grass" => (0.2, 0.6, 0.9, true, false),
        "liquid" => (0.3, 0.3, 0.8, false, true),
        other => panic!("未知颜色: {other}"),
    }
}

#[test]
fn golden_tile_renderer_matches_cpp() {
    let json = read_golden("render/tile_renderer.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"bright\": "))
        .collect();
    assert!(!lines.is_empty(), "tile_renderer golden 为空");

    let mut vertex_total = 0usize;
    for line in lines {
        let shape = shape_by_name(field(line, "shape"));
        let (center, neighbor) = bright_by_name(field(line, "bright"));
        let (render, no_culling) = cull_by_name(field(line, "cull"));
        let (r, g, b, is_grass, is_liquid) = color_by_name(field(line, "color"));
        let tex = field_i32(line, "tex");
        let x = field_i32(line, "x");
        let y = field_i32(line, "y");
        let z = field_i32(line, "z");
        let want_changed = field_i32(line, "changed") == 1;

        let level = TestLevel {
            center,
            neighbor,
            render,
        };

        let mut t = Tesselator::new();
        t.begin(Mode::Quads);
        let changed = tesselate_block_in_world(
            &mut t,
            &level,
            &shape,
            x,
            y,
            z,
            r,
            g,
            b,
            is_grass,
            is_liquid,
            no_culling,
            &|_face| tex,
            None,
        );
        let got = t.end();

        assert_eq!(changed, want_changed, "changed: {line}");
        let want_verts: Vec<&str> = {
            let raw = field(line, "verts");
            if raw.is_empty() {
                Vec::new()
            } else {
                raw.split('|').collect()
            }
        };
        assert_eq!(got.len(), want_verts.len(), "顶点数: {line}");
        for (i, (gv, wv)) in got.iter().zip(want_verts.iter()).enumerate() {
            assert_eq!(vertex_bits(gv), *wv, "第 {i} 个顶点: {line}");
        }
        vertex_total += got.len();
    }
    assert!(vertex_total > 10000, "顶点总数偏少: {vertex_total}");
}

fn simple_level(center: f32, n: f32) -> TestLevel {
    TestLevel {
        center,
        neighbor: [n; 6],
        render: [true; 6],
    }
}

/// 六个面的亮度系数：DOWN 0.5 / UP 1.0 / N-S 0.8 / W-E 0.6。
#[test]
fn face_brightness_coefficients() {
    let level = simple_level(1.0, 1.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &FaceParams::FULL,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        false,
        &|_| 0,
        None,
    );
    let got = t.end();
    // 6 面 × 4 输入顶点 = 24 个输入，经四边形展开成 36 个输出顶点
    assert_eq!(got.len(), 36, "六面全渲染 = 36 输出顶点");

    let r_of = |v: &Vertex| (v.color & 0xff) as f32 / 255.0;
    // 每面输出 6 个顶点（4 输入经四边形展开），面 f 从 6*f 开始
    // DOWN=0, UP=1, NORTH=2, SOUTH=3, WEST=4, EAST=5
    assert!(
        (r_of(&got[0]) - 0.5).abs() < 0.01,
        "DOWN 系数 0.5，实际 {}",
        r_of(&got[0])
    );
    assert!(
        (r_of(&got[6]) - 1.0).abs() < 0.01,
        "UP 系数 1.0，实际 {}",
        r_of(&got[6])
    );
    assert!(
        (r_of(&got[12]) - 0.8).abs() < 0.01,
        "NORTH 系数 0.8，实际 {}",
        r_of(&got[12])
    );
    assert!(
        (r_of(&got[18]) - 0.8).abs() < 0.01,
        "SOUTH 系数 0.8，实际 {}",
        r_of(&got[18])
    );
    assert!(
        (r_of(&got[24]) - 0.6).abs() < 0.01,
        "WEST 系数 0.6，实际 {}",
        r_of(&got[24])
    );
    assert!(
        (r_of(&got[30]) - 0.6).abs() < 0.01,
        "EAST 系数 0.6，实际 {}",
        r_of(&got[30])
    );
}

/// 草方块强制 `r=g=b=1`，忽略传入颜色。
#[test]
fn grass_forces_white() {
    let level = simple_level(1.0, 1.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &FaceParams::FULL,
        0,
        0,
        0,
        0.1,
        0.2,
        0.3,
        true,
        false,
        false,
        &|_| 0,
        None,
    );
    let got = t.end();
    // UP 面从第 6 个顶点开始（每面 6 个输出顶点）
    assert_eq!(got[6].color, 0xffffffff, "草方块应为纯白");
}

/// UP 面的亮度替换是**双条件**（`yy1 != 1` 且非液体）。
#[test]
fn up_face_replacement_is_double_condition() {
    // 场景 1：yy1 = 1（满格）⇒ 不替换，用邻居亮度 0.2
    let level = TestLevel {
        center: 1.0,
        neighbor: [0.2; 6],
        render: [true; 6],
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &FaceParams::FULL,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        false,
        &|_| 0,
        None,
    );
    let got = t.end();
    let r = (got[6].color & 0xff) as f32 / 255.0;
    assert!((r - 0.2).abs() < 0.01, "满格 UP 应用邻居亮度 0.2，实际 {r}");

    // 场景 2：yy1 = 0.5（半砖）⇒ 替换为中心亮度 1.0
    let half = FaceParams::new(0.0, 0.0, 0.0, 1.0, 0.5, 1.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &half,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        false,
        &|_| 0,
        None,
    );
    let got = t.end();
    let r = (got[6].color & 0xff) as f32 / 255.0;
    assert!((r - 1.0).abs() < 0.01, "半砖 UP 应用中心亮度 1.0，实际 {r}");

    // 场景 3：半砖但液体 ⇒ 不替换（双条件）
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &half,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        true,
        false,
        &|_| 0,
        None,
    );
    let got = t.end();
    let r = (got[6].color & 0xff) as f32 / 255.0;
    assert!((r - 0.2).abs() < 0.01, "液体不替换亮度，实际 {r}");
}

/// `no_culling` 强制渲染全部六面。
#[test]
fn no_culling_renders_all_faces() {
    let level = TestLevel {
        center: 1.0,
        neighbor: [1.0; 6],
        render: [false; 6],
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    let changed = tesselate_block_in_world(
        &mut t,
        &level,
        &FaceParams::FULL,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        true,
        &|_| 0,
        None,
    );
    assert!(changed);
    // 6 面 × 4 输入 = 24 → 展开成 36 输出
    assert_eq!(t.end().len(), 36, "no_culling 应渲染 36 输出顶点");
}

/// 全部剔除时返回 `false` 且无顶点。
#[test]
fn all_culled_returns_false() {
    let level = TestLevel {
        center: 1.0,
        neighbor: [1.0; 6],
        render: [false; 6],
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    let changed = tesselate_block_in_world(
        &mut t,
        &level,
        &FaceParams::FULL,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        false,
        &|_| 0,
        None,
    );
    assert!(!changed);
    assert_eq!(t.end().len(), 0);
}

/// UV 的 `-0.01f` 防渗色与越界 `15.99f` 回退。
#[test]
fn uv_bleed_guard_and_overflow_fallback() {
    let level = simple_level(1.0, 1.0);

    // 满格：u1 = (0 + 1*16 - 0.01)/256
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &FaceParams::FULL,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        false,
        &|_| 0,
        None,
    );
    let got = t.end();
    let u0 = got[0].u;
    let u1 = got[2].u;
    assert_eq!(u0, 0.0, "u0 应为 0");
    assert!(
        (u1 - 15.99 / 256.0).abs() < 1e-6,
        "u1 应为 15.99/256，实际 {u1}"
    );

    // 越界形状：xx1 > 1 ⇒ 回退到 15.99f 整格
    let over = FaceParams::new(0.0, 0.0, 0.0, 1.5, 1.0, 1.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &over,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        false,
        &|_| 0,
        None,
    );
    let got = t.end();
    let u1_over = got[2].u;
    assert!(
        (u1_over - 15.99 / 256.0).abs() < 1e-6,
        "越界应回退到 15.99/256，实际 {u1_over}"
    );
}

/// `fixed_texture` 覆盖传入的 tex。
#[test]
fn fixed_texture_overrides() {
    let level = simple_level(1.0, 1.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &FaceParams::FULL,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        false,
        &|_| 0,   // 传入 tex = 0
        Some(37), // fixed = 37
    );
    let got = t.end();
    // tex=37 ⇒ xt = (37 & 0xf) << 4 = 5 << 4 = 80 ⇒ u0 = 80/256
    assert!(
        (got[0].u - 80.0 / 256.0).abs() < 1e-6,
        "fixed_texture 应生效，u0 实际 {}",
        got[0].u
    );
}

/// 侧面的「中心亮度替换」用 `xx0 > 0` / `xx1 < 1` / `zz0 > 0` / `zz1 < 1`。
///
/// 必须用**收窄**的形状（xx0 > 0）才能区分 `>` 与 `<`：
/// 满格时 `xx0 == 0`，`xx0 > 0` 与 `xx0 < 0` 都为假，无法区分。
#[test]
fn side_face_replacement_conditions() {
    let level = TestLevel {
        center: 1.0,
        neighbor: [0.2; 6],
        render: [true; 6],
    };

    // 收窄形状：xx0 = 0.25（西侧有间隙）⇒ WEST 应用中心亮度
    let narrowed = FaceParams::new(0.25, 0.0, 0.25, 0.75, 1.0, 0.75);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &narrowed,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        false,
        &|_| 0,
        None,
    );
    let got = t.end();

    // 面 f 从 6*f 开始：WEST=4 ⇒ got[24]，EAST=5 ⇒ got[30]
    // NORTH=2 ⇒ got[12]，SOUTH=3 ⇒ got[18]
    // 中心亮度替换后仍乘面系数：WEST/EAST 0.6，NORTH/SOUTH 0.8
    let r = |i: usize| (got[i].color & 0xff) as f32 / 255.0;
    assert!(
        (r(24) - 0.6).abs() < 0.01,
        "xx0=0.25 > 0 ⇒ WEST 用中心亮度 1.0 × 系数 0.6，实际 {}",
        r(24)
    );
    assert!(
        (r(30) - 0.6).abs() < 0.01,
        "xx1=0.75 < 1 ⇒ EAST 用中心亮度 1.0 × 系数 0.6，实际 {}",
        r(30)
    );
    assert!(
        (r(12) - 0.8).abs() < 0.01,
        "zz0=0.25 > 0 ⇒ NORTH 用中心亮度 1.0 × 系数 0.8，实际 {}",
        r(12)
    );
    assert!(
        (r(18) - 0.8).abs() < 0.01,
        "zz1=0.75 < 1 ⇒ SOUTH 用中心亮度 1.0 × 系数 0.8，实际 {}",
        r(18)
    );

    // 对照：满格时四个侧面都用邻居亮度 0.2
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_block_in_world(
        &mut t,
        &level,
        &FaceParams::FULL,
        0,
        0,
        0,
        1.0,
        1.0,
        1.0,
        false,
        false,
        false,
        &|_| 0,
        None,
    );
    let got = t.end();
    // 满格时用邻居亮度 0.2，仍乘面系数
    let r = |i: usize| (got[i].color & 0xff) as f32 / 255.0;
    for (idx, name, coef) in [
        (12, "NORTH", 0.8f32),
        (18, "SOUTH", 0.8),
        (24, "WEST", 0.6),
        (30, "EAST", 0.6),
    ] {
        assert!(
            (r(idx) - 0.2 * coef).abs() < 0.01,
            "满格 {name} 应用邻居亮度 0.2 × 系数 {coef} = {}，实际 {}",
            0.2 * coef,
            r(idx)
        );
    }
}
