//! 死亡屏幕对拍（PORT-CLIENT-015，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_death_screen_cases()）。

use mc_client::death_screen::{DeathClick, DeathScreen};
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
fn golden_death_screen_matches_cpp() {
    let json = read_golden("gui/death_screen.json");
    let font = load_font();
    let mut checks = 0usize;

    // 布局
    let gl = case_lines(&json, "layout");
    for (i, touch) in [false, true].iter().enumerate() {
        let mut d = DeathScreen::new(320, 240, *touch);
        d.setup_positions();
        let got = format!(
            "{}:{},{}:{}x{}|{}:{},{}:{}x{}",
            d.respawn.id,
            d.respawn.x,
            d.respawn.y,
            d.respawn.width,
            d.respawn.height,
            d.title.id,
            d.title.x,
            d.title.y,
            d.title.width,
            d.title.height
        );
        assert_eq!(sfield(gl[i], "args"), got, "layout {i}");
        checks += 1;
    }

    // 背景渐变
    let d = DeathScreen::new(320, 240, false);
    let mut t = Tesselator::new();
    let v = d.render_background(&mut t);
    check_verts(&json, "background", &v, &mut checks);

    // 死亡文案
    let mut t = Tesselator::new();
    let v = d.title_text(&font, &mut t);
    check_verts(&json, "title", &v, &mut checks);
    let gp = case_lines(&json, "title_pos");
    assert_eq!(
        sfield(gp[0], "args"),
        format!("{}:{}:{}", 320 / 2 / 2, 240 / 8, bits(2.0))
    );
    checks += 1;

    // 可见性
    let gv = case_lines(&json, "visible");
    for (i, tick) in [0, 29, 30].iter().enumerate() {
        let mut d = DeathScreen::new(320, 240, false);
        d.tick = *tick;
        assert_eq!(
            sfield(gv[i], "args"),
            (d.buttons_visible() as i32).to_string(),
            "visible {i}"
        );
        checks += 1;
    }

    // 点击（含等待期守卫）
    let gc = case_lines(&json, "click");
    for (i, (tick, id)) in [(29, 1), (30, 1), (30, 2), (30, 7)].iter().enumerate() {
        let mut d = DeathScreen::new(320, 240, false);
        d.tick = *tick;
        let a = match d.button_clicked(*id) {
            DeathClick::Respawn => "respawn",
            DeathClick::MainMenu => "main_menu",
            DeathClick::None => "none",
        };
        assert_eq!(
            sfield(gc[i], "args"),
            format!("{}:{}", a, d.has_chosen as i32),
            "click {i}"
        );
        checks += 1;
    }

    assert!(checks >= 12, "检查点过少: {checks}");
}

#[test]
fn respawn_button_is_left_of_title() {
    let mut d = DeathScreen::new(320, 240, false);
    d.setup_positions();
    assert_eq!(d.respawn.width, 80);
    assert_eq!(d.respawn.x, 160 - 80 - 10);
    assert_eq!(d.title.x, 170);
    assert!(d.respawn.x < d.title.x);
}
