//! Tesselator 顶点累积 golden 对拍（PORT-RENDER-001，L0）。
//!
//! `tests/golden/render/tesselator.json` 由 C++ 侧逐行复刻 `Tesselator.cpp` 生成。
//! 逐位比较每个顶点的 6 个字段（x/y/z/u/v/color）。

use mc_render::tesselator::{Mode, Tesselator, Vertex};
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

fn parse_bits1(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).expect("hex"))
}

fn verts_of(line: &str) -> Vec<&str> {
    let raw = field(line, "verts");
    if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('|').collect()
    }
}

fn check_verts(case: &str, got: &[Vertex], want: &[&str]) {
    assert_eq!(got.len(), want.len(), "{case} 顶点数");
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        assert_eq!(vertex_bits(g), *w, "{case} 第 {i} 个顶点");
    }
}

#[test]
fn golden_tesselator_vertex_cases() {
    let json = read_golden("render/tesselator.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.contains("\"case\": "))
        .collect();
    assert!(!lines.is_empty(), "tesselator golden 为空");

    let mut seen = std::collections::HashSet::new();
    for line in lines {
        let case = field(line, "case");
        seen.insert(case.to_string());

        match case {
            "quad_basic" => {
                let mut t = Tesselator::new();
                t.begin(Mode::Quads);
                t.vertex(0.0, 0.0, 0.0);
                t.vertex(1.0, 0.0, 0.0);
                t.vertex(1.0, 1.0, 0.0);
                t.vertex(0.0, 1.0, 0.0);
                let got = t.end();
                check_verts(case, &got, &verts_of(line));
            }
            "quad_two" => {
                let mut t = Tesselator::new();
                t.begin(Mode::Quads);
                for q in 0..2 {
                    let b = q as f32;
                    t.vertex(b, b, 0.0);
                    t.vertex(b + 1.0, b, 0.0);
                    t.vertex(b + 1.0, b + 1.0, 0.0);
                    t.vertex(b, b + 1.0, 0.0);
                }
                let got = t.end();
                check_verts(case, &got, &verts_of(line));
            }
            "quad_tex_color" => {
                let mut t = Tesselator::new();
                t.begin(Mode::Quads);
                t.color_rgba(255, 128, 64, 200);
                t.tex(0.0, 0.0);
                t.vertex(0.0, 0.0, 0.0);
                t.tex(1.0, 0.0);
                t.vertex(1.0, 0.0, 0.0);
                t.tex(1.0, 1.0);
                t.vertex(1.0, 1.0, 0.0);
                t.tex(0.0, 1.0);
                t.vertex(0.0, 1.0, 0.0);
                let got = t.end();
                check_verts(case, &got, &verts_of(line));
            }
            "scale2d" => {
                let mut t = Tesselator::new();
                t.begin(Mode::Quads);
                t.scale2d(2.0, 3.0);
                t.scale2d(0.5, 0.5);
                for i in 1..=4 {
                    let v = i as f32;
                    t.vertex(v, v, v);
                }
                let got = t.end();
                check_verts(case, &got, &verts_of(line));
            }
            "offset" => {
                let mut t = Tesselator::new();
                t.begin(Mode::Quads);
                t.offset(10.0, 20.0, 30.0);
                t.add_offset(1.0, 2.0, 3.0);
                t.vertex(0.0, 0.0, 0.0);
                t.vertex(1.0, 0.0, 0.0);
                t.vertex(1.0, 1.0, 0.0);
                t.vertex(0.0, 1.0, 0.0);
                let got = t.end();
                check_verts(case, &got, &verts_of(line));
            }
            "non_quads" => {
                let mut t = Tesselator::new();
                t.begin(Mode::Other);
                t.vertex(0.0, 0.0, 0.0);
                t.vertex(1.0, 0.0, 0.0);
                t.vertex(1.0, 1.0, 0.0);
                t.vertex(0.0, 1.0, 0.0);
                let got = t.end();
                check_verts(case, &got, &verts_of(line));
            }
            "nocolor" => {
                let mut t = Tesselator::new();
                t.begin(Mode::Quads);
                t.color_rgba(255, 0, 0, 255);
                t.no_color();
                t.color_rgba(0, 255, 0, 255);
                for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    t.vertex(x, y, 0.0);
                }
                assert_eq!(
                    format!("{:08x}", t.get_color()),
                    field(line, "color"),
                    "noColor 后 color 应保持为 0xff0000ff"
                );
                let got = t.end();
                assert_eq!(got.len(), 6);
            }
            // 这两类由独立测试校验
            "color_pack" | "color_f32" => {}
            other => panic!("未知用例: {other}"),
        }
    }

    for expected in [
        "quad_basic",
        "quad_two",
        "quad_tex_color",
        "scale2d",
        "offset",
        "non_quads",
        "nocolor",
        "color_pack",
        "color_f32",
    ] {
        assert!(seen.contains(expected), "用例 {expected} 未覆盖");
    }
}

fn field_i32(line: &str, key: &str) -> i32 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

#[test]
fn golden_tesselator_color_pack() {
    let json = read_golden("render/tesselator.json");
    let mut n = 0;
    for line in json.lines().map(|l| l.trim().trim_end_matches(',')) {
        if !line.starts_with("{\"a\": ") || !line.contains("color_pack") {
            continue;
        }
        let r = field_i32(line, "r");
        let g = field_i32(line, "g");
        let b = field_i32(line, "b");
        let a = field_i32(line, "a");
        let want = field(line, "packed");

        let mut t = Tesselator::new();
        t.color_rgba(r, g, b, a);
        assert_eq!(
            format!("{:08x}", t.get_color()),
            want,
            "ABGR 打包 r={r} g={g} b={b} a={a}"
        );
        n += 1;
    }
    assert_eq!(n, 6, "应有 6 个 color_pack 用例");
}

#[test]
fn golden_tesselator_color_f32_truncates() {
    let json = read_golden("render/tesselator.json");
    let mut n = 0;
    for line in json.lines().map(|l| l.trim().trim_end_matches(',')) {
        if !line.starts_with("{\"a\": ") || !line.contains("color_f32") {
            continue;
        }
        let r = parse_bits1(field(line, "r"));
        let g = parse_bits1(field(line, "g"));
        let b = parse_bits1(field(line, "b"));
        let a = parse_bits1(field(line, "a"));
        let want = field(line, "packed");

        let mut t = Tesselator::new();
        t.color_f32(r, g, b, a);
        assert_eq!(
            format!("{:08x}", t.get_color()),
            want,
            "浮点颜色截断 r={r} g={g} b={b} a={a}"
        );
        n += 1;
    }
    assert_eq!(n, 4, "应有 4 个 color_f32 用例");
}

/// 四边形展开顺序是 `v0 v1 v2 v0 v2 v3`（**不是** `v0 v1 v2 v0 v1 v3`）。
///
/// 原因：源 `Tesselator.cpp:264-288` 的循环里 `p` 每轮都 `++p`，
/// 所以 i=1 时 `_varray[p - 2]` 指向的是 v2 而非 v1：
///
/// ```text
/// 进入时 p = 3（v0,v1,v2 在 0,1,2）
/// i=0: src = varray[p-3] = varray[0] = v0  → push, p=4
/// i=1: src = varray[p-2] = varray[2] = v2  ← p 已递增，故取到 v2
/// 然后写入 v3
/// ```
///
/// 三角形 1 = (v0, v1, v2)，三角形 2 = (**v0, v2**, v3)。
#[test]
fn quad_expansion_order() {
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    t.vertex(10.0, 0.0, 0.0); // v0
    t.vertex(20.0, 0.0, 0.0); // v1
    t.vertex(30.0, 0.0, 0.0); // v2
    t.vertex(40.0, 0.0, 0.0); // v3
    let got = t.end();
    assert_eq!(got.len(), 6);
    let xs: Vec<f32> = got.iter().map(|v| v.x).collect();
    assert_eq!(xs, vec![10.0, 20.0, 30.0, 10.0, 30.0, 40.0]);
}

/// `z` 不乘 `scale2d` 的缩放（源 `Tesselator.cpp:305`）。
#[test]
fn z_is_not_scaled() {
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    t.scale2d(2.0, 3.0);
    t.vertex(1.0, 1.0, 5.0);
    t.vertex(1.0, 1.0, 5.0);
    t.vertex(1.0, 1.0, 5.0);
    t.vertex(1.0, 1.0, 5.0);
    let got = t.end();
    assert_eq!(got[0].x, 2.0, "x 应乘 sx");
    assert_eq!(got[0].y, 3.0, "y 应乘 sy");
    assert_eq!(got[0].z, 5.0, "z 不应乘缩放");
}

/// `scale2d` 是累乘而非赋值。
#[test]
fn scale2d_multiplies() {
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    t.scale2d(2.0, 2.0);
    t.scale2d(3.0, 4.0);
    t.vertex(1.0, 1.0, 0.0);
    t.vertex(1.0, 1.0, 0.0);
    t.vertex(1.0, 1.0, 0.0);
    t.vertex(1.0, 1.0, 0.0);
    let got = t.end();
    assert_eq!(got[0].x, 6.0, "2*3=6");
    assert_eq!(got[0].y, 8.0, "2*4=8");
}

/// `offset` 赋值、`addOffset` 累加。
#[test]
fn offset_assigns_add_offset_accumulates() {
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    t.offset(100.0, 100.0, 100.0);
    t.offset(1.0, 2.0, 3.0); // 赋值 ⇒ 覆盖
    t.add_offset(10.0, 20.0, 30.0); // 累加
    t.vertex(0.0, 0.0, 0.0);
    t.vertex(0.0, 0.0, 0.0);
    t.vertex(0.0, 0.0, 0.0);
    t.vertex(0.0, 0.0, 0.0);
    let got = t.end();
    assert_eq!(got[0].x, 11.0, "1 + 10 = 11");
    assert_eq!(got[0].y, 22.0, "2 + 20 = 22");
    assert_eq!(got[0].z, 33.0, "3 + 30 = 33");
}

/// 浮点颜色用**截断**而非四舍五入：`0.999 * 255 = 254.745` → 254。
#[test]
fn float_color_truncates_not_rounds() {
    let mut t = Tesselator::new();
    t.color_f32(0.999, 0.999, 0.999, 1.0);
    let packed = t.get_color();
    let r = packed & 0xff;
    assert_eq!(r, 254, "0.999*255=254.745 截断应为 254，不是 255");
}

/// 颜色钳位：超范围值被夹到 [0, 255]。
#[test]
fn color_clamps_to_range() {
    let mut t = Tesselator::new();
    t.color_rgba(-10, 300, 128, 100);
    let packed = t.get_color();
    assert_eq!(packed & 0xff, 0, "r=-10 应钳位到 0");
    assert_eq!((packed >> 8) & 0xff, 255, "g=300 应钳位到 255");
    assert_eq!((packed >> 16) & 0xff, 128);
    assert_eq!((packed >> 24) & 0xff, 100);
}

/// ABGR 打包：`a<<24 | b<<16 | g<<8 | r`。
#[test]
fn color_packs_as_abgr() {
    let mut t = Tesselator::new();
    t.color_rgba(0x11, 0x22, 0x33, 0x44);
    assert_eq!(t.get_color(), 0x44332211);
}

/// `begin` 重置颜色/纹理标志。
#[test]
fn begin_resets_flags() {
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    t.color_rgba(255, 0, 0, 255);
    t.tex(0.5, 0.5);
    let _ = t.end();

    t.begin(Mode::Quads);
    t.vertex(0.0, 0.0, 0.0);
    t.vertex(1.0, 0.0, 0.0);
    t.vertex(1.0, 1.0, 0.0);
    t.vertex(0.0, 1.0, 0.0);
    let got = t.end();
    // 第二次 begin 后 hasColor/hasTexture 已重置 ⇒ 顶点无颜色无纹理
    assert_eq!(got[0].color, 0, "begin 应重置 hasColor");
    assert_eq!(got[0].u, 0.0, "begin 应重置 hasTexture");
}

/// 非四边形模式不展开。
#[test]
fn non_quads_mode_does_not_expand() {
    let mut t = Tesselator::new();
    t.begin(Mode::Other);
    for _ in 0..4 {
        t.vertex(0.0, 0.0, 0.0);
    }
    assert_eq!(t.end().len(), 4, "非四边形模式应保持 4 个顶点");
}

/// `no_color` 后 color 调用被忽略，`enable_color` 恢复。
#[test]
fn no_color_then_enable() {
    let mut t = Tesselator::new();
    t.color_rgba(255, 0, 0, 255);
    let before = t.get_color();
    t.no_color();
    t.color_rgba(0, 255, 0, 255);
    assert_eq!(t.get_color(), before, "noColor 时 color 应被忽略");
    t.enable_color();
    t.color_rgba(0, 255, 0, 255);
    assert_ne!(t.get_color(), before, "enableColor 后应生效");
}
