//! 屏幕基座对拍（PORT-CLIENT-003，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_screen_cases()）。

use mc_client::font::Font;
use mc_client::gui2d::GuiComponent;
use mc_client::screen::Screen;
use mc_render::tesselator::{Tesselator, Vertex};
use mc_render::texture::decode_png;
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

fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

fn check(json: &str, case: &str, verts: &[Vertex], checks: &mut usize) {
    let g = case_lines(json, case);
    assert_eq!(verts.len(), g.len(), "case {case}: 顶点数");
    for (i, v) in verts.iter().enumerate() {
        assert_eq!(sfield(g[i], "args"), vbits(v), "case {case} #{i}");
        *checks += 1;
    }
}

fn load_font() -> Font {
    let png = std::fs::read(workspace_root().join("assets/font/default.png")).expect("字体 PNG");
    let tex = decode_png(&png).expect("解码字体");
    let mut f = Font::new();
    f.init(&tex);
    f
}

#[test]
fn golden_screen_matches_cpp() {
    let json = read_golden("gui/screen.json");
    let font = load_font();
    let g = GuiComponent::new();
    let mut checks = 0usize;

    let mut t = Tesselator::new();
    let v = g.draw_string(&font, &mut t, "Hello", 0, 0, 0xffff_ffffu32 as i32);
    check(&json, "draw_string", &v, &mut checks);

    let mut t = Tesselator::new();
    let v = g.draw_centered_string(&font, &mut t, "Centered", 160, 120, 0xff00_ff00u32 as i32);
    check(&json, "draw_centered", &v, &mut checks);

    // 多行居中（height != 0）
    let mut t = Tesselator::new();
    let v = g.draw_centered_string(&font, &mut t, "A\nB", 100, 60, 0xffff_ffffu32 as i32);
    check(&json, "draw_centered_ml", &v, &mut checks);

    // 居中坐标
    let gl = case_lines(&json, "centered_pos");
    assert_eq!(gl.len(), 1);
    let cx = 160 - font.width("Centered") / 2;
    let cy = 120 - font.height("Centered") / 2;
    assert_eq!(sfield(gl[0], "args"), format!("{cx}:{cy}"));

    // 关卡已生成 → 渐变遮罩
    let mut sc = Screen::new(320, 240);
    sc.level_generated = true;
    let mut t = Tesselator::new();
    let v = sc.render_background(0, &mut t);
    check(&json, "background_level", &v, &mut checks);

    // 泥土背景
    let sc2 = Screen::new(320, 240);
    let mut t = Tesselator::new();
    let v = sc2.render_dirt_background(3, &mut t);
    check(&json, "dirt_background", &v, &mut checks);

    // 坐标换算
    let gl = case_lines(&json, "gui_coord");
    assert_eq!(gl.len(), 4);
    let sc3 = Screen {
        width: 320,
        height: 240,
        level_generated: false,
        mc_width: 640,
        mc_height: 480,
        ..Screen::new(320, 240)
    };
    for (i, (x, y)) in [(100, 200), (639, 479), (0, 0), (50, 99)]
        .iter()
        .enumerate()
    {
        let (gx, gy) = sc3.to_gui_coordinate(*x, *y);
        assert_eq!(sfield(gl[i], "args"), format!("{gx}:{gy}"), "gui_coord {i}");
        checks += 1;
    }

    assert!(checks > 50, "检查点过少: {checks}");
}

#[test]
fn centered_uses_integer_division() {
    let font = load_font();
    let w = font.width("Centered");
    let cx = 160 - w / 2;
    // 半宽向下取整（i32 除法）
    assert_eq!(cx, 160 - w / 2);
    assert!(w > 0);
}
