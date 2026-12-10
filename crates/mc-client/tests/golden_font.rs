//! 位图字体对拍（PORT-CLIENT-002，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_font_cases()，
//! 输入为 assets/font/default.png 解码后的 RGBA）。
//! Rust 侧直接解码同一 PNG，验证宽度推导、字形四边形与绘制顶点。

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

fn fnv1a64_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

fn load_font() -> Font {
    let png = std::fs::read(workspace_root().join("assets/font/default.png"))
        .expect("读取 assets/font/default.png");
    let tex = decode_png(&png).expect("解码字体纹理");
    assert_eq!((tex.width, tex.height), (128, 128));
    let mut f = Font::new();
    f.init(&tex);
    f
}

#[test]
fn golden_font_widths_match_cpp() {
    let json = read_golden("gui/font.json");
    let f = load_font();
    let g = case_lines(&json, "widths");
    assert_eq!(g.len(), 1);
    let expect = (0..256)
        .map(|i| f.char_widths[i].to_string())
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(sfield(g[0], "args"), expect, "字符宽度表");
}

#[test]
fn golden_font_glyphs_and_draw_match_cpp() {
    let json = read_golden("gui/font.json");
    let f = load_font();
    let mut checks = 0usize;

    // 全部字形四边形签名
    let mut joined = String::new();
    let mut n = 0usize;
    let mut t = Tesselator::new();
    for i in 0..256u32 {
        t.begin_quads();
        f.build_char(&mut t, i as u8, 0.0, 0.0);
        let verts = t.end();
        assert_eq!(verts.len(), 6, "字形 {i} 顶点数");
        for v in verts {
            if n > 0 {
                joined.push('|');
            }
            joined.push_str(&vbits(&v));
            n += 1;
        }
    }
    let g = case_lines(&json, "build_all");
    assert_eq!(g.len(), 1);
    assert_eq!(
        sfield(g[0], "args"),
        format!("{n}:{}", fnv1a64_hex(&joined))
    );

    // drawSlow 三组
    let cases: [(&str, &str, f32, f32, i32, bool); 2] = [
        (
            "draw_hello",
            "Hello, World!",
            4.5,
            7.25,
            0xffff_ffffu32 as i32,
            false,
        ),
        (
            "draw_multiline",
            "AB\nCD",
            0.0,
            0.0,
            0xff11_2233u32 as i32,
            false,
        ),
    ];
    for (name, s, x, y, color, darken) in cases {
        let gg = case_lines(&json, name);
        let mut t = Tesselator::new();
        let verts = f.draw_slow(&mut t, s, x, y, color, darken);
        assert_eq!(verts.len(), gg.len(), "case {name}: 顶点数");
        for (i, v) in verts.iter().enumerate() {
            assert_eq!(sfield(gg[i], "args"), vbits(v), "case {name} #{i}");
            checks += 1;
        }
    }

    // 无 alpha 分量 → 缺省 0xff
    {
        let gg = case_lines(&json, "draw_noalpha");
        let mut t = Tesselator::new();
        let verts = f.draw_slow(&mut t, "a", 1.0, 2.0, 0x0011_2233, false);
        assert_eq!(verts.len(), gg.len(), "draw_noalpha 顶点数");
        for (i, v) in verts.iter().enumerate() {
            assert_eq!(sfield(gg[i], "args"), vbits(v), "draw_noalpha #{i}");
            checks += 1;
        }
    }

    // 阴影（两遍）
    let gg = case_lines(&json, "draw_shadow");
    let mut t = Tesselator::new();
    let verts = f.draw_shadow_slow(&mut t, "Hi", 2.0, 3.0, 0xffff_ffffu32 as i32);
    assert_eq!(verts.len(), gg.len(), "draw_shadow 顶点数");
    for (i, v) in verts.iter().enumerate() {
        assert_eq!(sfield(gg[i], "args"), vbits(v), "draw_shadow #{i}");
        checks += 1;
    }

    assert!(checks > 100, "检查点过少: {checks}");
}

#[test]
fn golden_font_metrics_match_cpp() {
    let json = read_golden("gui/font.json");
    let f = load_font();
    let g = case_lines(&json, "metrics");
    assert_eq!(g.len(), 3);
    for (i, s) in ["Hello, World!", "AB\nCDEFG", "x"].iter().enumerate() {
        let expect = format!("{}:{}", f.width(s), f.height(s));
        assert_eq!(sfield(g[i], "args"), expect, "metrics {i}");
    }
}

#[test]
fn space_width_is_two() {
    let f = load_font();
    // 源对空格强制 x = 4-2 = 2 → 宽度 x+2 = 4
    assert_eq!(f.char_widths[b' ' as usize], 4);
}
