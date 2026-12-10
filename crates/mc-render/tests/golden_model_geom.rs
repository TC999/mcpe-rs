//! 模型几何层对拍（PORT-RENDER-013，L0）。
//!
//! golden 由 C++ 参考实现生成（`cpp/tools/golden/golden_gen.cpp` 的
//! `make_model_geom_cases()`，复刻 Cube/Polygon/ModelPart 的 tesselation）。
//! 本测试用 Rust 侧 `mc_render::model` 复算同组用例，逐位比对各输出顶点。

use mc_render::model::ModelPart;
use mc_render::tesselator::{Tesselator, Vertex};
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

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": \"");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {line}"))
        + pat.len();
    let rest = &line[start..];
    let end = rest
        .find('"')
        .unwrap_or_else(|| panic!("字段 {key} 无终止符: {line}"));
    &rest[..end]
}

fn field_usize(line: &str, key: &str) -> usize {
    let pat = format!("\"{key}\": ");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {line}"))
        + pat.len();
    let rest = &line[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end]
        .trim()
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn vbits(v: &Vertex) -> String {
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

/// 与 C++ 生成器用例一一对应（模型部件 + scale）。
fn build_case(name: &str) -> (ModelPart, f32) {
    match name {
        "cube_basic" => {
            let mut mp = ModelPart::new(0, 0);
            mp.add_box(0.0, 0.0, 0.0, 8, 8, 8);
            (mp, 1.0)
        }
        "cube_g" => {
            let mut mp = ModelPart::new(0, 0);
            mp.add_box_g(0.0, 0.0, 0.0, 8, 8, 8, 0.5);
            (mp, 1.0)
        }
        "cube_mirror" => {
            let mut mp = ModelPart::new(0, 0);
            mp.set_mirror(true);
            mp.add_box(0.0, 0.0, 0.0, 8, 8, 8);
            (mp, 1.0)
        }
        "cube_uv" => {
            let mut mp = ModelPart::new(16, 8);
            mp.add_box(0.0, 0.0, 0.0, 8, 8, 8);
            (mp, 1.0)
        }
        "cube_scale" => {
            let mut mp = ModelPart::new(0, 0);
            mp.add_box_g(-1.0, -2.0, -3.0, 4, 6, 2, 0.25);
            (mp, 0.5)
        }
        "modelpart_multi" => {
            let mut mp = ModelPart::new(0, 0);
            mp.add_box(0.0, 0.0, 0.0, 4, 4, 4);
            mp.add_box_g(2.0, 2.0, 2.0, 2, 3, 1, 0.1);
            (mp, 1.0)
        }
        "cube_flat" => {
            let mut mp = ModelPart::new(0, 0);
            mp.add_box(0.0, 0.0, 0.0, 3, 2, 5);
            (mp, 1.0)
        }
        other => panic!("未知 model_geom 用例: {other}"),
    }
}

#[test]
fn golden_model_geom_matches_cpp() {
    let json = read_golden("render/model_geom.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"case\": "))
        .collect();
    assert!(!lines.is_empty(), "model_geom golden 为空");

    let mut checked = 0usize;
    for line in lines {
        let name = field(line, "case");
        let expect_n = field_usize(line, "n");
        let expect = field(line, "verts");

        let (mp, scale) = build_case(name);
        let mut t = Tesselator::new();
        let verts = mp.compile(&mut t, scale);

        assert_eq!(verts.len(), expect_n, "用例 {name} 顶点数不符");
        let got = verts.iter().map(vbits).collect::<Vec<_>>().join("|");
        assert_eq!(got, expect, "用例 {name} 顶点位串不一致");
        checked += 1;
    }

    assert_eq!(checked, 7, "model_geom 用例数应为 7");
}

#[test]
fn cube_six_faces_expand_to_36_vertices() {
    // 每个 Cube：6 面 × 4 顶点输入 = 24 → 四边形展开为 36 输出顶点。
    let mut mp = ModelPart::new(0, 0);
    mp.add_box(0.0, 0.0, 0.0, 8, 8, 8);
    let mut t = Tesselator::new();
    let verts = mp.compile(&mut t, 1.0);
    assert_eq!(verts.len(), 36);
    // 所有顶点颜色为 (255,255,255,255) 的 ABGR。
    assert!(verts.iter().all(|v| v.color == 0xffff_ffff));
}
