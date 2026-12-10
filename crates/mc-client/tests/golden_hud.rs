//! HUD 槽位与文字对拍（PORT-CLIENT-007，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_hud_cases()）。

use mc_client::font::Font;
use mc_client::hud::{
    cube_smooth_step, item_count_itoa, render_on_select_item_name_text, render_slot_text, HudLayout,
};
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

fn check_state<'a>(json: &'a str, case: &str, i: usize) -> &'a str {
    let g = case_lines(json, case);
    sfield(g[i], "args")
}

fn check_verts(json: &str, case: &str, verts: &[Vertex], checks: &mut usize) {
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
fn golden_hud_matches_cpp() {
    let json = read_golden("gui/hud.json");
    let font = load_font();
    let hud = HudLayout::default();
    let mut checks = 0usize;

    // 槽位命中
    let pts = [
        (320, 440),
        (150, 400),
        (151, 400),
        (150, 405),
        (300, 470),
        (0, 0),
        (320, 471),
        (319, 449),
        (320, 427),
    ];
    for (i, (x, y)) in pts.iter().enumerate() {
        assert_eq!(
            check_state(&json, "slot_id", i),
            hud.get_slot_id_at(*x, *y).to_string(),
            "slot_id {i}"
        );
        checks += 1;
    }

    // 槽位位置
    for (i, slot) in [0, 4, 8].iter().enumerate() {
        let (px, py) = hud.get_slot_pos(*slot);
        assert_eq!(
            check_state(&json, "slot_pos", i),
            format!("{px}:{py}"),
            "slot_pos {i}"
        );
        checks += 1;
    }

    // 矩形区域
    for (i, side) in [-1, 0, 1].iter().enumerate() {
        let (x0, y0, x1, y1) = hud.get_rectangle_area(*side);
        let expect = format!("{},{},{},{}", bits(x0), bits(y0), bits(x1), bits(y1));
        assert_eq!(check_state(&json, "rect", i), expect, "rect {i}");
        checks += 1;
    }

    // 像素对齐
    for (i, v) in [0.0f32, 1.0, 2.5, -3.75].iter().enumerate() {
        assert_eq!(
            check_state(&json, "floor_align", i),
            bits(hud.floor_align_to_screen_pixel(*v)),
            "floor_align {i}"
        );
        checks += 1;
    }

    // itoa
    for (i, c) in [-1, 0, 1, 5, 9, 10, 42, 99, 100, 150].iter().enumerate() {
        let bytes = item_count_itoa(*c);
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            check_state(&json, "itoa", i),
            format!("{}:{}", bytes.len(), hex),
            "itoa {i}"
        );
        checks += 1;
    }

    // smoothstep
    for (i, p) in [0.0f32, 0.25, 0.5, 0.75, 1.0].iter().enumerate() {
        assert_eq!(
            check_state(&json, "smooth", i),
            bits(cube_smooth_step(*p)),
            "smooth {i}"
        );
        checks += 1;
    }

    // 数量文本
    for c in [2, 10, 99, 100] {
        let mut t = Tesselator::new();
        let v = render_slot_text(&font, &mut t, c, true, 10.0, 20.0, true).expect("应有文字");
        check_verts(&json, &format!("slot_text_{c}"), &v, &mut checks);
    }
    let mut t = Tesselator::new();
    let v = render_slot_text(&font, &mut t, 5, false, 5.0, 6.0, true).expect("应有文字");
    check_verts(&json, "slot_text_infinite", &v, &mut checks);

    // 数量 <= 1 不绘制
    let mut t = Tesselator::new();
    assert!(render_slot_text(&font, &mut t, 1, true, 0.0, 0.0, true).is_none());

    // 选中物品名淡出
    for (i, overlay) in [0.0f32, 0.5, 0.72, 0.8, 0.85, 0.9, 1.0].iter().enumerate() {
        let mut t = Tesselator::new();
        let r = render_on_select_item_name_text(&font, &mut t, *overlay, "Dirt", 320, 60);
        let expect = match &r {
            None => "none".to_string(),
            Some((alpha, _)) => alpha.to_string(),
        };
        assert_eq!(
            check_state(&json, "name_alpha", i),
            expect,
            "name_alpha {i}"
        );
        checks += 1;
        if let Some((_, verts)) = r {
            if !verts.is_empty() {
                check_verts(&json, &format!("name_{i}"), &verts, &mut checks);
            }
        }
    }

    assert!(checks > 60, "检查点过少: {checks}");
}

#[test]
fn count_itoa_formats() {
    assert_eq!(item_count_itoa(-1), Vec::<u8>::new());
    assert_eq!(item_count_itoa(7), b"7".to_vec());
    assert_eq!(item_count_itoa(42), b"42".to_vec());
    assert_eq!(item_count_itoa(100), b"99+".to_vec());
    assert_eq!(item_count_itoa(999), b"99+".to_vec());
}
