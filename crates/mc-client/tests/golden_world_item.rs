//! 世界列表条目绘制对拍（PORT-CLIENT-027，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_world_item_cases()）。

use mc_client::font::Font;
use mc_client::world_item::{item_image_quad, item_layout, item_texts};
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

fn load_font() -> Font {
    let png = std::fs::read(workspace_root().join("assets/font/default.png")).expect("字体 PNG");
    let tex = decode_png(&png).expect("解码字体");
    let mut f = Font::new();
    f.init(&tex);
    f
}

#[test]
fn golden_world_item_matches_cpp() {
    let json = read_golden("gui/world_item.json");
    let font = load_font();
    let mut checks = 0usize;

    // 几何与颜色
    let gl = case_lines(&json, "layout");
    for (i, x) in [100, -40, 400].iter().enumerate() {
        let l = item_layout(320, 120, *x, 60);
        let got = format!(
            "{},{},{}:{}:{}:{}",
            l.center_x, l.text_x, l.text_y, l.text_color, l.text_color2, l.image_y
        );
        assert_eq!(sfield(gl[i], "args"), got, "layout {i}");
        checks += 1;
    }

    // 四行文字
    let l = item_layout(320, 120, 100, 60);
    let lines_arr = [
        "World A".to_string(),
        "2026-01-01".to_string(),
        "worlda".to_string(),
        "Creative".to_string(),
    ];
    let mut t = Tesselator::new();
    let v = item_texts(&font, &mut t, &l, &lines_arr);
    let g = case_lines(&json, "texts");
    assert_eq!(v.len(), g.len(), "texts 顶点数");
    for (i, vert) in v.iter().enumerate() {
        assert_eq!(sfield(g[i], "args"), vbits(vert), "texts #{i}");
        checks += 1;
    }

    // 预览图
    let mut t = Tesselator::new();
    let v = item_image_quad(&mut t, &l, 0.0);
    let g = case_lines(&json, "image");
    assert_eq!(v.len(), g.len(), "image 顶点数");
    for (i, vert) in v.iter().enumerate() {
        assert_eq!(sfield(g[i], "args"), vbits(vert), "image #{i}");
        checks += 1;
    }

    assert!(checks > 60, "检查点过少: {checks}");
}

#[test]
fn brightness_clamps() {
    // 远离中心时 a0 触底 0.2（textColor = 51*0x010101）
    let far = item_layout(320, 120, 1000, 0);
    assert_eq!(far.text_color, 51 * 0x010101);
    // 居中时 a0 被夹到 1.0（textColor = 255*0x010101）
    let mid = item_layout(320, 120, 100, 0);
    assert_eq!(mid.text_color, 255 * 0x010101);
}
