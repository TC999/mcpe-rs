//! 模型几何烘焙对拍（PORT-RENDER-021，L0）。
//!
//! golden 由 `cpp/tools/golden/golden_gen.cpp` 的 `make_model_bake_cases()` 生成：
//! 复刻 ModelPart::render 的三分支，在 draw 点把局部顶点按当前栈顶矩阵变换。

use mc_render::entity_model::HumanoidModel;
use mc_render::model::ModelPart;
use mc_render::model_bake::{bake_part, bake_parts};
use mc_render::tesselator::Vertex;
use mc_render::transform::TransformStack;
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
        .unwrap_or_else(|| panic!("字段 {key} 无终止符"));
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
    rest[..end].trim().parse().expect("字段不是整数")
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

/// 源在 app 启动时调用 `Mth::initMth()`；对拍前必须建表，否则 `sin/cos` 全为 0。
fn ensure_mth() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(mc_core::mth::init_mth);
}

fn build_case(name: &str) -> Vec<Vertex> {
    ensure_mth();
    match name {
        "humanoid" => {
            let ascale = 1.0f32 / 16.0f32;
            let mut m = HumanoidModel::new(0.0, 0.0);
            m.setup_anim(3.0, 1.0, 0.5, 30.0, 20.0);
            let mut st = TransformStack::new();
            st.translate(0.25, 1.5, -0.75);
            st.rotate(180.0 - 45.0, 0.0, 1.0, 0.0);
            st.scale(-1.0, -1.0, 1.0);
            st.translate(0.0, -24.0 * ascale - 0.125 / 16.0, 0.0);
            let mut out = Vec::new();
            let parts = m.parts();
            bake_parts(&parts, ascale, &mut st, &mut out);
            out
        }
        "tree" => {
            let mut root = ModelPart::new(0, 0);
            root.add_box(0.0, 0.0, 0.0, 4, 4, 4);
            let mut a = ModelPart::new(0, 0);
            a.tex_offs(8, 8);
            a.add_box_g(-1.0, -1.0, -1.0, 2, 3, 4, 0.1);
            a.set_pos(1.0, 2.0, 3.0);
            a.x_rot = 30.0;
            a.y_rot = 20.0;
            a.z_rot = 10.0;
            let mut a0 = ModelPart::new(0, 0);
            a0.add_box(0.0, 0.0, 0.0, 1, 2, 1);
            a0.set_pos(0.5, -1.0, 2.0);
            a0.y_rot = 45.0;
            a.children.push(a0);
            let mut a1 = ModelPart::new(0, 0);
            a1.add_box(0.0, 0.0, 0.0, 2, 2, 2);
            a1.visible = false;
            a.children.push(a1);
            let mut b = ModelPart::new(0, 0);
            b.add_box(0.0, 0.0, 0.0, 3, 1, 2);
            b.set_pos(2.0, 0.0, -1.0);
            let mut b0 = ModelPart::new(0, 0);
            b0.add_box(-2.0, 0.0, 0.0, 2, 2, 2);
            b0.x_rot = -15.0;
            b.children.push(b0);
            root.children.push(a);
            root.children.push(b);
            let mut c = ModelPart::new(0, 0);
            c.add_box(0.0, 0.0, 0.0, 2, 2, 2);
            c.set_pos(4.0, 0.0, 0.0);
            c.visible = false;
            root.children.push(c);
            let mut d = ModelPart::new(0, 0);
            d.add_box(1.0, 1.0, 1.0, 1, 1, 1);
            root.children.push(d);
            let mut st = TransformStack::new();
            let mut out = Vec::new();
            bake_parts(&[("root", &root)], 0.5, &mut st, &mut out);
            out
        }
        "mirror_g" => {
            let mut p = ModelPart::new(16, 8);
            p.set_mirror(true);
            p.add_box_g(-1.0, -2.0, -3.0, 4, 6, 2, 0.25);
            p.set_pos(1.0, -2.0, 0.5);
            p.x_rot = 15.0;
            p.y_rot = -25.0;
            p.z_rot = 40.0;
            let mut st = TransformStack::new();
            st.scale(2.0, 1.0, 0.5);
            let mut out = Vec::new();
            bake_part(&p, "mirror_g", 1.0, &mut st, &mut out);
            out
        }
        other => panic!("未知 model_bake 用例: {other}"),
    }
}

#[test]
fn golden_model_bake_matches_cpp() {
    let json = read_golden("render/model_bake.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"case\": "))
        .collect();
    assert!(!lines.is_empty(), "model_bake golden 为空");

    let mut checked = 0usize;
    for line in lines {
        let name = field(line, "case");
        let expect_n = field_usize(line, "n");
        let expect = field(line, "verts");
        let verts = build_case(name);
        assert_eq!(verts.len(), expect_n, "用例 {name} 顶点数不符");
        let got = verts.iter().map(vbits).collect::<Vec<_>>().join("|");
        assert_eq!(got, expect, "用例 {name} 顶点位串不一致");
        checked += 1;
    }
    assert_eq!(checked, 3, "model_bake 用例数应为 3");
}

#[test]
fn transform_vertex_preserves_uv_and_color() {
    let v = Vertex {
        x: 1.0,
        y: 2.0,
        z: 3.0,
        u: 0.25,
        v: 0.75,
        color: 0xff112233,
    };
    let mut st = TransformStack::new();
    st.translate(10.0, 20.0, 30.0);
    let out = mc_render::model_bake::transform_vertex(st.current(), &v);
    assert_eq!((out.x, out.y, out.z), (11.0, 22.0, 33.0));
    assert_eq!((out.u, out.v, out.color), (0.25, 0.75, 0xff112233));
}
