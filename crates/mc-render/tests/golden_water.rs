//! TileRenderer 水方块 golden 对拍（PORT-RENDER-005，L0）。

use mc_render::tesselator::{Mode, Tesselator, Vertex};
use mc_render::tile_renderer::{
    get_water_height, tesselate_water_in_world, BlockFace, MaterialKind, RenderLevel,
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

/// 解析 `"h": [a, b, c, d]`（内部含逗号，不能用通用 field）。
fn parse_h_array(line: &str) -> [f32; 4] {
    let start = line
        .find("\"h\": [")
        .unwrap_or_else(|| panic!("缺少 h 数组: {line}"))
        + 6;
    let rest = &line[start..];
    let end = rest
        .find(']')
        .unwrap_or_else(|| panic!("h 数组无终止符: {line}"));
    let vals: Vec<f32> = rest[..end]
        .split(',')
        .map(|s| {
            s.trim()
                .parse()
                .unwrap_or_else(|e| panic!("h 元素解析失败: {e}"))
        })
        .collect();
    assert_eq!(vals.len(), 4, "h 数组应为 4 个元素");
    [vals[0], vals[1], vals[2], vals[3]]
}

/// 水渲染测试世界（源 WLevel）。
///
/// 部分字段仅为镜像源结构体（亮度/贴图由参数传入），clippy 检查放宽。
#[allow(dead_code)]
struct WaterLevel {
    face: [bool; 6],
    h: [f32; 4],
    angle: f32,
    tex_up: i32,
    tex_up_slope: i32,
    tex_side: [i32; 4],
    br_up: f32,
    br_down: f32,
    br_side: [f32; 4],
}

impl RenderLevel for WaterLevel {
    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        // 方块在 (0,0,0)：中心 → br_up；(0,-1,0) → br_down；四个侧面邻居
        if x == 0 && y == 0 && z == 0 {
            return self.br_up;
        }
        if x == 0 && y == -1 && z == 0 {
            return self.br_down;
        }
        if x == 0 && y == 0 && z == -1 {
            return self.br_side[0];
        }
        if x == 0 && y == 0 && z == 1 {
            return self.br_side[1];
        }
        if x == -1 && y == 0 && z == 0 {
            return self.br_side[2];
        }
        if x == 1 && y == 0 && z == 0 {
            return self.br_side[3];
        }
        1.0
    }

    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, face: BlockFace) -> bool {
        self.face[face.as_i32() as usize]
    }
}

/// getWaterHeight 测试世界（源 WHLevel）。
///
/// 方块在 (0,0,0)：四角为 (0,0), (-1,0), (0,-1), (-1,-1)，
/// 索引 `[mx][mz]`，mx 1=x-1，mz 1=z-1。
struct HeightLevel {
    mat: [[i32; 2]; 2],
    mat_top: [[i32; 2]; 2],
    data: [[i32; 2]; 2],
}

impl RenderLevel for HeightLevel {
    fn get_brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
        1.0
    }

    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> bool {
        false
    }

    fn get_material_kind(&self, x: i32, y: i32, z: i32) -> MaterialKind {
        let mx = if x == -1 { 1 } else { 0 };
        let mz = if z == -1 { 1 } else { 0 };
        let m = if y == 1 {
            self.mat_top[mx][mz]
        } else {
            self.mat[mx][mz]
        };
        match m {
            1 => MaterialKind::Solid,
            2 => MaterialKind::Water,
            3 => MaterialKind::Lava,
            _ => MaterialKind::NonSolid,
        }
    }

    fn get_data(&self, x: i32, _y: i32, z: i32) -> i32 {
        let mx = if x == -1 { 1 } else { 0 };
        let mz = if z == -1 { 1 } else { 0 };
        self.data[mx][mz]
    }
}

fn angle_by_name(name: &str) -> f32 {
    match name {
        "flat" => -1000.0,
        "zero" => 0.0,
        "slope" => 1.2,
        other => panic!("未知 angle: {other}"),
    }
}

fn face_by_name(name: &str) -> [bool; 6] {
    match name {
        "all" => [true; 6],
        "only_up" => [false, true, false, false, false, false],
        "only_dn" => [true, false, false, false, false, false],
        "only_n" => [false, false, true, false, false, false],
        "none" => [false; 6],
        other => panic!("未知 face: {other}"),
    }
}

fn height_case(name: &str) -> HeightLevel {
    match name {
        "top_water" => HeightLevel {
            mat: [[2, 2], [2, 2]],
            mat_top: [[2, 2], [2, 2]],
            data: [[0, 0], [0, 0]],
        },
        "depth0" => HeightLevel {
            mat: [[2, 2], [2, 2]],
            mat_top: [[0, 0], [0, 0]],
            data: [[0, 0], [0, 0]],
        },
        "depth3" => HeightLevel {
            mat: [[2, 2], [2, 2]],
            mat_top: [[0, 0], [0, 0]],
            data: [[3, 3], [3, 3]],
        },
        "depth8" => HeightLevel {
            mat: [[2, 2], [2, 2]],
            mat_top: [[0, 0], [0, 0]],
            data: [[8, 8], [8, 8]],
        },
        "mixed" => HeightLevel {
            mat: [[2, 0], [0, 2]],
            mat_top: [[0, 0], [0, 0]],
            data: [[2, 0], [0, 2]],
        },
        "all_air" => HeightLevel {
            mat: [[0, 0], [0, 0]],
            mat_top: [[0, 0], [0, 0]],
            data: [[0, 0], [0, 0]],
        },
        "with_solid" => HeightLevel {
            mat: [[1, 2], [2, 1]],
            mat_top: [[0, 0], [0, 0]],
            data: [[4, 4], [4, 4]],
        },
        "lava_mix" => HeightLevel {
            mat: [[3, 0], [0, 3]],
            mat_top: [[0, 0], [0, 0]],
            data: [[5, 0], [0, 5]],
        },
        "lava_top" => HeightLevel {
            mat: [[2, 2], [2, 2]],
            mat_top: [[3, 3], [3, 3]],
            data: [[1, 1], [1, 1]],
        },
        "gradient" => HeightLevel {
            mat: [[2, 2], [2, 2]],
            mat_top: [[0, 0], [0, 0]],
            data: [[1, 2], [3, 4]],
        },
        "depth7" => HeightLevel {
            mat: [[2, 2], [2, 2]],
            mat_top: [[0, 0], [0, 0]],
            data: [[7, 7], [7, 7]],
        },
        "two_water" => HeightLevel {
            mat: [[2, 1], [1, 2]],
            mat_top: [[0, 0], [0, 0]],
            data: [[6, 6], [6, 6]],
        },
        other => panic!("未知 height 用例: {other}"),
    }
}

#[test]
fn golden_water_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/water.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"angle\": ") || l.starts_with("{\"height\": "))
        .collect();
    assert!(!lines.is_empty(), "water golden 为空");

    let mut vertex_total = 0usize;
    let mut height_total = 0usize;
    for line in lines {
        let kind = field(line, "kind");
        match kind {
            "water" => {
                let angle = angle_by_name(field(line, "angle"));
                let bright = field(line, "bright");
                let face = face_by_name(field(line, "face"));
                let h = parse_h_array(line);
                let tex = field_i32(line, "tex");
                let want_changed = field_i32(line, "changed") == 1;
                let want_n = field_i32(line, "n");

                let (br_up, br_down, br_side) = if bright == "uniform" {
                    (1.0, 1.0, [1.0; 4])
                } else {
                    (0.7, 0.3, [0.1, 0.2, 0.3, 0.4])
                };

                let level = WaterLevel {
                    face,
                    h,
                    angle,
                    tex_up: tex,
                    tex_up_slope: tex + 16,
                    tex_side: [tex, tex + 8, tex + 16, tex + 24],
                    br_up,
                    br_down,
                    br_side,
                };

                let mut t = Tesselator::new();
                t.begin(Mode::Quads);
                let changed = tesselate_water_in_world(
                    &mut t,
                    &level,
                    0,
                    0,
                    0,
                    h,
                    angle,
                    tex,
                    tex + 16,
                    [tex, tex + 8, tex + 16, tex + 24],
                );
                let got = t.end();

                assert_eq!(changed, want_changed, "changed: {line}");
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
            "water_height" => {
                // mat 字段值如 "depth0" / "top_water_lava"；
                // C++ 侧按名字对应：无 "_lava" 后缀 → water 变体
                let mat_raw = field(line, "mat");
                let (base, is_water) = match mat_raw.strip_suffix("_lava") {
                    Some(b) => (b, false),
                    None => (mat_raw, true),
                };
                let level = height_case(base);
                let got = get_water_height(&level, 0, 0, 0, is_water);
                let want = f32::from_bits(
                    u32::from_str_radix(field(line, "height"), 16)
                        .unwrap_or_else(|e| panic!("height 不是 hex: {e}")),
                );
                assert_eq!(
                    got.to_bits(),
                    want.to_bits(),
                    "water_height [{mat_raw}]: got {:08x}, want {:08x}",
                    got.to_bits(),
                    want.to_bits()
                );
                height_total += 1;
            }
            other => panic!("未知 kind: {other}"),
        }
    }

    assert!(vertex_total > 1500, "顶点总数偏少: {vertex_total}");
    assert!(height_total >= 15, "water_height 用例偏少: {height_total}");
}

// ═══════════════════════════════════════════════════════════════════════════════
// 变异测试（PORT-RENDER-005）
// ═══════════════════════════════════════════════════════════════════════════════

fn water_level_all_faces(h: [f32; 4], angle: f32) -> WaterLevel {
    WaterLevel {
        face: [true; 6],
        h,
        angle,
        tex_up: 0,
        tex_up_slope: 37,
        tex_side: [0, 8, 16, 24],
        br_up: 1.0,
        br_down: 1.0,
        br_side: [1.0; 4],
    }
}

/// 顶面 UV 的 `256.5f` 分母（源刻意设计，改 256 会改变波纹扰动幅度）。
#[test]
fn top_uv_uses_256_5_denominator() {
    mc_core::mth::init_mth();
    // angle=0：s = sin(0)*8/256.5 = 0，c = cos(0)*8/256.5 = 8/256.5 ≈ 0.031188
    // 顶点 0 的 u = uc - c - s = 16/256 - 8/256.5（uc 取 slope 贴图 tex=37）
    let level = water_level_all_faces([0.0, 0.0, 0.0, 0.0], 0.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_water_in_world(
        &mut t,
        &level,
        0,
        0,
        0,
        [0.0; 4],
        0.0,
        0,
        37,
        [0, 8, 16, 24],
    );
    let got = t.end();
    let c = 8.0f32 / 256.5;
    let want_u = (80.0 + 16.0) / 256.0 - c;
    assert!(
        (got[0].u - want_u).abs() < 1e-6,
        "顶面 u 应为 (96/256 - 8/256.5) = {}，实际 {}（若误用 256 分母则为 {}）",
        want_u,
        got[0].u,
        (96.0f32) / 256.0 - 8.0 / 256.0
    );
}

/// 侧面 UV 的 `-0.01f` 防渗色。
#[test]
fn side_uv_minus_0_01() {
    let level = water_level_all_faces([0.5, 0.5, 0.5, 0.5], -1000.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_water_in_world(
        &mut t,
        &level,
        0,
        0,
        0,
        [0.5; 4],
        -1000.0,
        0,
        37,
        [0, 8, 16, 24],
    );
    let got = t.end();
    // 顶面 6 输出 + 底面 6 输出后，侧面 face0（NORTH）从第 12 个开始
    // 顶点 12：u0 = 0/256；顶点 14：u1 = (0 + 16 - 0.01)/256
    let want_u1 = (16.0 - 0.01) / 256.0;
    assert!(
        (got[14].u - want_u1).abs() < 1e-7,
        "侧面 u1 应为 (16-0.01)/256，实际 {}",
        got[14].u
    );
}

/// 侧面 `v01/v02` 的 `(1 - h)` 反转。
#[test]
fn side_v_uses_one_minus_h() {
    // hh0 = 0 → 反转后 v01 = 16/256；不反转则 v01 = 0
    let level = water_level_all_faces([0.0, 0.0, 0.0, 0.0], -1000.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_water_in_world(
        &mut t,
        &level,
        0,
        0,
        0,
        [0.0; 4],
        -1000.0,
        0,
        37,
        [0, 8, 16, 24],
    );
    let got = t.end();
    // 侧面 face0 顶点 12：v01 = (0 + (1-0)*16)/256 = 16/256
    let want_v01 = 16.0 / 256.0;
    assert!(
        (got[12].v - want_v01).abs() < 1e-7,
        "侧面 v01 应为 (1-h)*16/256 = 16/256，实际 {}",
        got[12].v
    );
}

/// 侧面高度映射表：face0（NORTH）用 `h0/h3`（顶点 y = hh0 与 hh1）。
#[test]
fn side_height_table_face0() {
    // h0 = 0.2，h3 = 0.8 → face0 的顶点 y 应出现 0.2 与 0.8
    let h = [0.2, 0.4, 0.6, 0.8];
    let level = water_level_all_faces(h, -1000.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_water_in_world(&mut t, &level, 0, 0, 0, h, -1000.0, 0, 37, [0, 8, 16, 24]);
    let got = t.end();
    // 侧面 face0 的 4 个输入顶点 y：hh0=0.2, hh1=0.8, 0, 0
    // 输出中第 12、13 个顶点的 y 分别对应 hh0 与 hh1
    assert!(
        (got[12].y - 0.2).abs() < 1e-6,
        "face0 首顶点 y 应为 h0=0.2，实际 {}",
        got[12].y
    );
    assert!(
        (got[13].y - 0.8).abs() < 1e-6,
        "face0 次顶点 y 应为 h3=0.8，实际 {}",
        got[13].y
    );
}

/// `getWaterHeight` 的 ×10 分支：d==0 的角与 d=3 的角混合时，×10 改变结果。
#[test]
fn water_height_depth0_times_ten() {
    // 角 (0,0) 深度 0（×10），其余三角深度 3
    let level = HeightLevel {
        mat: [[2, 2], [2, 2]],
        mat_top: [[0, 0], [0, 0]],
        data: [[0, 3], [3, 3]],
    };
    let got = get_water_height(&level, 0, 0, 0, true);
    // 带 ×10：h = 11/9 + 3*(4/9) = 23/9，count = 11 + 3 = 14 → 1 - 23/126
    let want = 1.0 - (23.0 / 9.0) / 14.0;
    assert!(
        (got - want).abs() < 1e-6,
        "d==0 角应 ×10：期望 {want}，实际 {got}"
    );
}

/// 顶面贴图选择：`angle > -999` 时用 `tex_up_slope`。
#[test]
fn top_texture_selection_by_angle() {
    mc_core::mth::init_mth();
    // angle = -1000（无水流）→ 用 tex_up = 0（xt=0, yt=0）
    let level = water_level_all_faces([0.0; 4], -1000.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_water_in_world(
        &mut t,
        &level,
        0,
        0,
        0,
        [0.0; 4],
        -1000.0,
        0,
        37,
        [0, 8, 16, 24],
    );
    let got = t.end();
    // 无水流：uc = (0 + 0.5*16)/256 = 8/256；s = sin(-1000)*8/256.5，
    // 但 angle 先被归零，s/c 用 angle=0 计算 = (0, 8/256.5)
    // 顶点 0 的 u = uc - c - s = 8/256 - 8/256.5
    let c0 = 8.0f32 / 256.5;
    assert!(
        (got[0].u - (8.0f32 / 256.0 - c0)).abs() < 1e-6,
        "无水流顶面 u 应为 8/256 - 8/256.5，实际 {}",
        got[0].u
    );

    // angle = 0（有水流）→ 用 tex_up_slope = 37（xt=80, yt=0），uc = (80+16)/256
    let level = water_level_all_faces([0.0; 4], 0.0);
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_water_in_world(
        &mut t,
        &level,
        0,
        0,
        0,
        [0.0; 4],
        0.0,
        0,
        37,
        [0, 8, 16, 24],
    );
    let got = t.end();
    let c = 8.0 / 256.5;
    let want_u = (80.0 + 16.0) / 256.0 - c;
    assert!(
        (got[0].u - want_u).abs() < 1e-7,
        "有水流顶面 u 应为 (96-8/256.5)/256 系，实际 {}",
        got[0].u
    );
}

/// 侧面亮度系数：`face < 2 → ×0.8`，`face >= 2 → ×0.6`。
#[test]
fn side_brightness_coefficients() {
    let level = WaterLevel {
        face: [true; 6],
        h: [0.0; 4],
        angle: -1000.0,
        tex_up: 0,
        tex_up_slope: 37,
        tex_side: [0, 8, 16, 24],
        br_up: 1.0,
        br_down: 1.0,
        br_side: [1.0; 4],
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_water_in_world(
        &mut t,
        &level,
        0,
        0,
        0,
        [0.0; 4],
        -1000.0,
        0,
        37,
        [0, 8, 16, 24],
    );
    let got = t.end();
    // 顶点色红通道：face0（NORTH）×0.8 → 204；face2（WEST）×0.6 → 153
    let r = |i: usize| (got[i].color & 0xff) as i32;
    // 侧面 face0 从第 12 个输出开始，face2 从第 24 个开始
    assert_eq!(r(12), 204, "face0 亮度应 ×0.8 → 204");
    assert_eq!(r(24), 153, "face2 亮度应 ×0.6 → 153");
}

/// 六面全不渲染 → 返回 `false` 且无顶点。
#[test]
fn water_all_culled_returns_false() {
    let level = WaterLevel {
        face: [false; 6],
        h: [0.0; 4],
        angle: -1000.0,
        tex_up: 0,
        tex_up_slope: 37,
        tex_side: [0, 8, 16, 24],
        br_up: 1.0,
        br_down: 1.0,
        br_side: [1.0; 4],
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    let changed = tesselate_water_in_world(
        &mut t,
        &level,
        0,
        0,
        0,
        [0.0; 4],
        -1000.0,
        0,
        37,
        [0, 8, 16, 24],
    );
    assert!(!changed, "全剔除应返回 false");
    assert_eq!(t.end().len(), 0);
}
