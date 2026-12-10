//! 按钮组件对拍（PORT-CLIENT-004，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_button_cases()）。

use mc_client::button::{blank_button, Button};
use mc_client::font::Font;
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

fn base_button() -> Button {
    Button::new(1, 20, 40, 200, 24, "Done")
}

#[test]
fn golden_button_matches_cpp() {
    let json = read_golden("gui/button.json");
    let font = load_font();
    let mut checks = 0usize;

    let mut t = Tesselator::new();
    let v = base_button().render_bg(&mut t, false, 0, 0);
    check(&json, "bg_plain", &v, &mut checks);

    let mut b = base_button();
    b.selected = true;
    let mut t = Tesselator::new();
    let v = b.render_bg(&mut t, false, 0, 0);
    check(&json, "bg_selected", &v, &mut checks);

    let mut b = base_button();
    b.elem.active = false;
    let mut t = Tesselator::new();
    let v = b.render_bg(&mut t, false, 0, 0);
    check(&json, "bg_inactive", &v, &mut checks);

    let mut b = base_button();
    b.currently_down = true;
    let mut t = Tesselator::new();
    let v = b.render_bg(&mut t, true, 100, 50);
    check(&json, "bg_hover_touch", &v, &mut checks);

    let mut t = Tesselator::new();
    let v = base_button().render(&font, &mut t, false, 0, 0);
    check(&json, "render_full", &v, &mut checks);

    let mut b = base_button();
    b.selected = true;
    let mut t = Tesselator::new();
    let v = b.render_face(&font, &mut t, false, 0, 0);
    check(&json, "face_selected", &v, &mut checks);

    let mut b = base_button();
    b.elem.active = false;
    let mut t = Tesselator::new();
    let v = b.render_face(&font, &mut t, false, 0, 0);
    check(&json, "face_inactive", &v, &mut checks);

    // 命中矩阵
    let b = base_button();
    let g = case_lines(&json, "hit");
    assert_eq!(g.len(), 6);
    for (i, (mx, my)) in [
        (20, 40),
        (219, 63),
        (220, 63),
        (20, 64),
        (19, 40),
        (100, 50),
    ]
    .iter()
    .enumerate()
    {
        let expect = format!(
            "{}:{}:{}",
            b.clicked(*mx, *my) as i32,
            b.is_inside(*mx, *my) as i32,
            b.get_y_image(b.hovered(false, *mx, *my))
        );
        assert_eq!(sfield(g[i], "args"), expect, "hit {i}");
        checks += 1;
    }

    let mut down = base_button();
    down.currently_down = true;
    let g = case_lines(&json, "hover_touch");
    assert_eq!(g.len(), 3);
    for (i, (touch, x, y)) in [(true, 100, 50), (true, 0, 0), (false, 100, 50)]
        .iter()
        .enumerate()
    {
        let expect = if down.hovered(*touch, *x, *y) {
            "1"
        } else {
            "0"
        };
        assert_eq!(sfield(g[i], "args"), expect, "hover_touch {i}");
        checks += 1;
    }

    // 非激活：命中但 clicked 为假
    let mut off = base_button();
    off.elem.active = false;
    let g = case_lines(&json, "hit_inactive");
    assert_eq!(g.len(), 2);
    for (i, (mx, my)) in [(100, 50), (20, 40)].iter().enumerate() {
        let expect = if off.clicked(*mx, *my) { "1" } else { "0" };
        assert_eq!(sfield(g[i], "args"), expect, "hit_inactive {i}");
        checks += 1;
    }

    assert!(checks > 40, "检查点过少: {checks}");
}

#[test]
fn hit_test_is_half_open() {
    let b = base_button();
    // 左闭右开：右下角 (220,64) 不算命中；右上角 (219,63) 算
    assert!(b.clicked(20, 40));
    assert!(b.clicked(219, 63));
    assert!(!b.clicked(220, 63));
    assert!(!b.clicked(20, 64));
}

#[test]
fn blank_button_is_invisible() {
    let b = blank_button(7, 0, 0, 10, 10);
    assert!(!b.elem.visible);
    assert!(b.elem.active);
    assert!(b.clicked(5, 5));
    assert_eq!(b.get_y_image(true), 2);
}
