//! TileRenderer 特殊形状 A golden 对拍（PORT-RENDER-004，L0）。
//!
//! 覆盖：火把 / 十字 / 茎 / 梯子 / 行。

use mc_render::tesselator::{Mode, Tesselator, Vertex};
use mc_render::tile_renderer::{
    tesselate_cross_in_world, tesselate_ladder_in_world, tesselate_row_in_world,
    tesselate_stem_in_world, tesselate_torch_in_world, BlockFace, RenderLevel,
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

/// 可选整数字段：缺失时返回默认值（torch/cross 用例无 data 字段）。
fn field_opt_i32(line: &str, key: &str, default: i32) -> i32 {
    if line.contains(&format!("\"{key}\": ")) {
        field_i32(line, key)
    } else {
        default
    }
}

fn parse_f32(line: &str, key: &str) -> f32 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是浮点: {e}"))
}

/// 小形状测试世界（源 SMLv）。
struct TestLevel {
    brightness: f32,
    data: i32,
    color: i32,
    light_emission: i32,
}

impl RenderLevel for TestLevel {
    fn get_brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
        self.brightness
    }

    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> bool {
        false
    }

    fn get_data(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        self.data
    }

    fn get_color(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        self.color
    }

    fn light_emission(&self, _tile_id: i32) -> i32 {
        self.light_emission
    }
}

fn bright_by_name(name: &str) -> f32 {
    match name {
        "one" => 1.0,
        "half" => 0.5,
        "zero" => 0.0,
        other => panic!("未知亮度: {other}"),
    }
}

fn color_by_name(name: &str) -> i32 {
    match name {
        "white" => 0x00ffffff,
        "red" => 0x00ff0000,
        "green" => 0x0000ff00,
        other => panic!("未知颜色: {other}"),
    }
}

#[test]
fn golden_special_shapes_a_matches_cpp() {
    let json = read_golden("render/special_shapes_a.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"bright\": "))
        .collect();
    assert!(!lines.is_empty(), "special_shapes_a golden 为空");

    let mut vertex_total = 0usize;
    let mut kinds = std::collections::HashSet::new();
    for line in lines {
        let kind = field(line, "kind");
        kinds.insert(kind.to_string());
        let bright = bright_by_name(field(line, "bright"));
        let color = color_by_name(field(line, "color"));
        let tex = field_i32(line, "tex");
        let x = field_i32(line, "x");
        let y = field_i32(line, "y");
        let z = field_i32(line, "z");
        let want_changed = field_i32(line, "changed") == 1;
        let want_n = field_i32(line, "n");

        let mut t = Tesselator::new();
        t.begin(Mode::Quads);

        let level = TestLevel {
            brightness: bright,
            data: field_opt_i32(line, "data", 0),
            color,
            light_emission: field_opt_i32(line, "light", 0),
        };

        let changed = match kind {
            "torch" => tesselate_torch_in_world(&mut t, &level, x, y, z, 0, tex, None),
            "cross" => tesselate_cross_in_world(
                &mut t,
                &level,
                x,
                y,
                z,
                field_i32(line, "tallgrass") != 0,
                tex,
                None,
            ),
            "stem" => tesselate_stem_in_world(
                &mut t,
                &level,
                x,
                y,
                z,
                field_i32(line, "dir"),
                parse_f32(line, "yy1"),
                tex,
                None,
            ),
            "ladder" => tesselate_ladder_in_world(&mut t, &level, x, y, z, tex, None),
            "row" => tesselate_row_in_world(&mut t, &level, x, y, z, tex, None),
            other => panic!("未知 kind: {other}"),
        };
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
            assert_eq!(vertex_bits(gv), *wv, "第 {i} 个顶点 [{kind}]: {line}");
        }
        vertex_total += got.len();
    }

    for need in ["torch", "cross", "stem", "ladder", "row"] {
        assert!(kinds.contains(need), "golden 缺少 kind: {need}");
    }
    assert!(vertex_total > 5000, "顶点总数偏少: {vertex_total}");
}

// ═══════════════════════════════════════════════════════════════════════════════
// 变异测试（PORT-RENDER-004）：每个断言守护一个易错点，注入缺陷必触发失败
// ═══════════════════════════════════════════════════════════════════════════════

/// 火把立地（dir=0）：20 输入顶点 → 30 输出顶点。
/// 守护：顶点数、四边形展开。
#[test]
fn torch_standing_vertex_count() {
    let level = TestLevel {
        brightness: 1.0,
        data: 0,
        color: -1,
        light_emission: 0,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_torch_in_world(&mut t, &level, 0, 0, 0, 0, 0, None);
    assert_eq!(t.end().len(), 30, "火把 20 输入应展开为 30 输出");
}

/// 火把 dir=1（朝西）：顶面顶点 x = (0 - 0.1) + 0.5 + (-0.4)*(1-10/16) - 1/16
/// = 0.4 - 0.15 - 0.0625 = 0.1875，y = 0.2 + 10/16 = 0.825。
/// 守护：dir 分支映射、`x += 0.5` 的顺序、顶面高度 h。
#[test]
fn torch_dir1_top_vertex_position() {
    let level = TestLevel {
        brightness: 1.0,
        data: 1,
        color: -1,
        light_emission: 0,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_torch_in_world(&mut t, &level, 0, 0, 0, 0, 0, None);
    let got = t.end();
    let v0 = &got[0];
    assert!(
        (v0.x - 0.1875).abs() < 1e-6,
        "dir=1 顶面首顶点 x 应为 0.1875，实际 {}",
        v0.x
    );
    assert!(
        (v0.y - 0.825).abs() < 1e-6,
        "dir=1 顶面首顶点 y 应为 0.825，实际 {}",
        v0.y
    );
}

/// 火把发光（lightEmission > 0）：亮度强制 1.0，顶点色为白。
/// 守护：`lightEmission[id] > 0 → br = 1.0`。
#[test]
fn torch_light_emission_forces_white() {
    let level = TestLevel {
        brightness: 0.2,
        data: 0,
        color: -1,
        light_emission: 1,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_torch_in_world(&mut t, &level, 0, 0, 0, 0, 0, None);
    let got = t.end();
    assert_eq!(got[0].color, 0xffffffff, "发光火把应为纯白");
}

/// 十字 tallgrass：存在 y 坐标不在 {0, 1} 的顶点（证明种子抖动生效）。
/// 守护：抖动分支未被漏掉、yt 偏移方向（-1.0 系数使 y 下移）。
#[test]
fn cross_tallgrass_jitter_applied() {
    let level = TestLevel {
        brightness: 1.0,
        data: 0,
        color: -1,
        light_emission: 0,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_cross_in_world(&mut t, &level, 1, 0, 0, true, 0, None);
    let got = t.end();
    assert_eq!(got.len(), 24, "十字 16 输入应展开为 24 输出");
    let jittered = got
        .iter()
        .any(|v| (v.y - 0.0).abs() > 1e-6 && (v.y - 1.0).abs() > 1e-6);
    assert!(jittered, "tallgrass 应存在 y 抖动的顶点");

    // 非 tallgrass：y 坐标只可能是 0 或 1
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_cross_in_world(&mut t, &level, 1, 0, 0, false, 0, None);
    let got = t.end();
    assert!(
        got.iter()
            .all(|v| (v.y - 0.0).abs() < 1e-6 || (v.y - 1.0).abs() < 1e-6),
        "非 tallgrass 的 y 应只有 0/1"
    );
}

/// 十字颜色：red(0x00ff0000) 时仅红通道非零。
/// 守护：getColor 的位解包（`(col >> 16) & 0xff`）。
#[test]
fn cross_color_unpacking() {
    let level = TestLevel {
        brightness: 1.0,
        data: 0,
        color: 0x00ff0000,
        light_emission: 0,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_cross_in_world(&mut t, &level, 0, 0, 0, false, 0, None);
    let got = t.end();
    let r = (got[0].color & 0xff) as i32;
    let g = ((got[0].color >> 8) & 0xff) as i32;
    let b = ((got[0].color >> 16) & 0xff) as i32;
    assert_eq!(r, 255, "红色通道应为 255");
    assert_eq!(g, 0, "绿色通道应为 0");
    assert_eq!(b, 0, "蓝色通道应为 0");
}

/// 茎（dir < 0）：v1 = (yt + 15.99 * h) / 256。
/// yy1 = 0.5、tex = 0 时 v1 = 7.995/256。
/// 守护：v1 乘 h（不乘则 v1 = 15.99/256）。
#[test]
fn stem_v1_multiplied_by_h() {
    let level = TestLevel {
        brightness: 1.0,
        data: 0,
        color: -1,
        light_emission: 0,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_stem_in_world(&mut t, &level, 0, 0, 0, -1, 0.5, 0, None);
    let got = t.end();
    assert_eq!(got.len(), 24, "茎纹理 16 输入应展开为 24 输出");
    let want_v1 = (15.99 * 0.5) / 256.0;
    assert!(
        got.iter().any(|v| (v.v - want_v1).abs() < 1e-7),
        "应存在 v = 15.99*0.5/256 的顶点，实际顶点 v 值: {:?}",
        got.iter().map(|v| v.v).collect::<Vec<_>>()
    );
}

/// 茎方向纹理（dir >= 2）：贴图 +16 换行。
/// tex = 0 → +16 → yt = 16 → v0 = 16/256；漏加则 v0 = 0。
/// 守护：`tex = getTexture(0, data) + 16`。
#[test]
fn stem_dir_texture_plus_16() {
    let level = TestLevel {
        brightness: 1.0,
        data: 0,
        color: -1,
        light_emission: 0,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_stem_in_world(&mut t, &level, 0, 0, 0, 2, 1.0, 0, None);
    let got = t.end();
    // 茎纹理 16 输入 → 24 输出；方向纹理 8 输入 → 12 输出；合计 36
    assert_eq!(got.len(), 36, "茎+方向纹理应为 36 输出顶点");
    let want_v0 = 16.0 / 256.0;
    assert!(
        got.iter().any(|v| (v.v - want_v0).abs() < 1e-7),
        "方向纹理应存在 v = 16/256 的顶点（tex+16），实际: {:?}",
        got.iter().map(|v| v.v).collect::<Vec<_>>()
    );
}

/// 茎方向纹理的 u0/u1 交换条件：`(dir + 1) / 2 % 2 == 1`。
/// dir=0 不交换（首顶点 u0 = 0）；dir=1 交换（首顶点 u = 15.99/256）。
/// 守护：整数除法交换条件。
#[test]
fn stem_dir_texture_u_swap_condition() {
    let level = TestLevel {
        brightness: 1.0,
        data: 0,
        color: -1,
        light_emission: 0,
    };
    // dir=0：不交换，竖面在 z=zm，首顶点 u = u0 = 0
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_stem_in_world(&mut t, &level, 0, 0, 0, 0, 1.0, 0, None);
    let got = t.end();
    // 方向纹理顶点从第 24 个开始（16 个茎纹理输出 + 8 个方向输入展开为 12）
    let dir_v = &got[24];
    assert!(
        (dir_v.u - 0.0).abs() < 1e-7,
        "dir=0 不交换，方向纹理首顶点 u 应为 0，实际 {}",
        dir_v.u
    );

    // dir=1：(1+1)/2 = 1，1%2 = 1 → 交换，首顶点 u = u1 = 15.99/256
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_stem_in_world(&mut t, &level, 0, 0, 0, 1, 1.0, 0, None);
    let got = t.end();
    let dir_v = &got[24];
    assert!(
        (dir_v.u - 15.99 / 256.0).abs() < 1e-7,
        "dir=1 应交换，方向纹理首顶点 u 应为 15.99/256，实际 {}",
        dir_v.u
    );
}

/// 梯子 face=5：顶点贴在 x + r = 0.05 平面；face=4：x = 1 - r = 0.95。
/// 守护：梯子面号与坐标映射（抄错面号则坐标整体偏移）。
#[test]
fn ladder_face_coordinate_mapping() {
    let level = TestLevel {
        brightness: 1.0,
        data: 5,
        color: -1,
        light_emission: 0,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_ladder_in_world(&mut t, &level, 0, 0, 0, 0, None);
    let got = t.end();
    assert_eq!(got.len(), 6, "梯子单面 4 输入应展开为 6 输出");
    assert!(
        got.iter().all(|v| (v.x - 0.05).abs() < 1e-6),
        "face=5 的顶点应全在 x=0.05 平面，实际: {:?}",
        got.iter().map(|v| v.x).collect::<Vec<_>>()
    );

    let level = TestLevel {
        brightness: 1.0,
        data: 4,
        color: -1,
        light_emission: 0,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_ladder_in_world(&mut t, &level, 0, 0, 0, 0, None);
    let got = t.end();
    assert!(
        got.iter().all(|v| (v.x - 0.95).abs() < 1e-6),
        "face=4 的顶点应全在 x=0.95 平面，实际: {:?}",
        got.iter().map(|v| v.x).collect::<Vec<_>>()
    );
}

/// 行：顶点 y 基座为 `y - 1/16`（y=0 时存在 y = -0.0625 的顶点）。
/// 守护：`y - 1 / 16.0f` 未被写成 `y`。
#[test]
fn row_y_offset_minus_one_sixteenth() {
    let level = TestLevel {
        brightness: 1.0,
        data: 0,
        color: -1,
        light_emission: 0,
    };
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    tesselate_row_in_world(&mut t, &level, 0, 0, 0, 0, None);
    let got = t.end();
    assert_eq!(got.len(), 48, "行 32 输入应展开为 48 输出");
    let want_y = -1.0 / 16.0;
    assert!(
        got.iter().any(|v| (v.y - want_y).abs() < 1e-7),
        "应存在 y = -1/16 的顶点，实际: {:?}",
        got.iter().map(|v| v.y).collect::<Vec<_>>()
    );
}
