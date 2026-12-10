//! GUI 2D 基元对拍（PORT-CLIENT-001，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_gui_component_cases()，
//! 复刻 GuiComponent.cpp 的 fill / fillGradient / fillHorizontalGradient / blit）。

use mc_client::gui2d::GuiComponent;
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

fn sfield<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": \"");
    let start = line.find(&pat).unwrap_or_else(|| panic!("缺少字段 {key}")) + pat.len();
    let rest = &line[start..];
    let end = rest.find('"').expect("字段无终止引号");
    &rest[..end]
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

fn check(json: &str, case: &str, verts: &[Vertex], checks: &mut usize) {
    let g: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect();
    assert_eq!(verts.len(), g.len(), "case {case}: 顶点数");
    for (i, v) in verts.iter().enumerate() {
        assert_eq!(sfield(g[i], "args"), vbits(v), "case {case} #{i}");
        *checks += 1;
    }
}

#[test]
fn golden_gui_component_matches_cpp() {
    let json = read_golden("gui/component.json");
    let mut checks = 0usize;
    let g = GuiComponent::new();

    let mut t = Tesselator::new();
    let v = g.fill_int(10, 20, 110, 60, 0x80ff_0000u32 as i32, &mut t);
    check(&json, "fill_int", &v, &mut checks);

    let mut t = Tesselator::new();
    let v = g.fill(0.5, -2.25, 64.75, 32.5, 0x2000_ff00u32 as i32, &mut t);
    check(&json, "fill_float", &v, &mut checks);

    let mut t = Tesselator::new();
    let v = g.fill_gradient_int(
        5,
        6,
        55,
        26,
        0xff33_6699u32 as i32,
        0x8033_ff99u32 as i32,
        &mut t,
    );
    check(&json, "fill_gradient", &v, &mut checks);

    let mut t = Tesselator::new();
    let v = g.fill_horizontal_gradient_int(
        5,
        6,
        55,
        26,
        0xff33_6699u32 as i32,
        0x8033_ff99u32 as i32,
        &mut t,
    );
    check(&json, "fill_hgradient", &v, &mut checks);

    let mut t = Tesselator::new();
    let v = g.blit_int(10, 20, 16, 32, 100, 40, 100, 40, &mut t);
    check(&json, "blit_int", &v, &mut checks);

    let g2 = GuiComponent { blit_offset: -3.25 };
    let mut t = Tesselator::new();
    let v = g2.blit(1.5, 2.5, 16, 32, 100.5, 40.5, 100, 40, &mut t);
    check(&json, "blit_float", &v, &mut checks);

    let g3 = GuiComponent::new();
    let mut t = Tesselator::new();
    let v = g3.blit_int(7, 8, 0, 0, 33, 11, 50, 30, &mut t);
    check(&json, "blit_sub", &v, &mut checks);

    // sw/sh 缺省 → 取 w/h
    let mut t = Tesselator::new();
    let v = g3.blit_int(3, 4, 8, 16, 64, 24, 0, 0, &mut t);
    check(&json, "blit_default", &v, &mut checks);

    // 浮点版本缺省 → (int)w / (int)h
    let mut t = Tesselator::new();
    let v = g3.blit(2.25, 3.75, 8, 16, 40.5, 20.25, 0, 0, &mut t);
    check(&json, "blit_float_default", &v, &mut checks);

    assert!(checks >= 20, "检查点过少: {checks}");
}

#[test]
fn fill_swaps_red_and_blue() {
    let g = GuiComponent::new();
    let mut t = Tesselator::new();
    // 0x80ff0000 (ARGB: a=0x80, r=0xff) → ABGR 0x800000ff
    let verts = g.fill_int(0, 0, 1, 1, 0x80ff_0000u32 as i32, &mut t);
    assert_eq!(verts[0].color, 0x8000_00ff);
    // 四边形 4 输入 → 6 输出顶点
    assert_eq!(verts.len(), 6);
}

#[test]
fn blit_uv_scale_is_one_over_256() {
    let g = GuiComponent::new();
    let mut t = Tesselator::new();
    // x=0,y=0,sx=0,sy=0,w=256,h=256 → 右下角 UV 为 (1,1)
    let v = g.blit_int(0, 0, 0, 0, 256, 256, 256, 256, &mut t);
    assert_eq!(bits(v[1].u), bits(1.0));
    assert_eq!(bits(v[1].v), bits(1.0));
    assert_eq!(bits(v[0].u), bits(0.0));
    assert_eq!(bits(v[0].v), bits(1.0));
}
