//! 开始菜单对拍（PORT-CLIENT-013，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_start_menu_cases()）。

use mc_client::font::Font;
use mc_client::start_menu::{LicenseAction, MenuClick, StartMenu};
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
fn golden_start_menu_matches_cpp() {
    let json = read_golden("gui/start_menu.json");
    let font = load_font();
    let mut checks = 0usize;

    // 布局
    let gl = case_lines(&json, "layout");
    for (i, (w, h)) in [(320, 240), (480, 320)].iter().enumerate() {
        let mut m = StartMenu::new(*w, *h);
        m.init("v0.6.1 alpha");
        m.setup_positions(&font);
        let got = format!(
            "{},{}:{},{}:{},{}:{},{}:{},{}:{}:{}",
            m.host.x,
            m.host.y,
            m.join.x,
            m.join.y,
            m.options.x,
            m.options.y,
            m.test.x,
            m.test.y,
            m.buy.x,
            m.buy.y,
            m.copyright_pos_x,
            m.version_pos_x
        );
        assert_eq!(sfield(gl[i], "args"), got, "layout {i}");
        checks += 1;
    }

    // 许可证
    let glic = case_lines(&json, "license");
    for (i, (ready, ok)) in [(true, true), (true, false), (false, true)]
        .iter()
        .enumerate()
    {
        let mut m = StartMenu::new(320, 240);
        m.init("v0.6.1 alpha");
        let action = m.license_update(*ready, *ok);
        let aname = match action {
            LicenseAction::Enable => "enable",
            LicenseAction::Disable => "disable",
            LicenseAction::OpenInvalid => "open_invalid",
        };
        let got = format!(
            "{}:{}{}{}",
            aname, m.host.active as i32, m.join.active as i32, m.options.active as i32
        );
        assert_eq!(sfield(glic[i], "args"), got, "license {i}");
        checks += 1;
    }

    // 先启用再禁用（覆盖 disable 分支）
    {
        let mut m = StartMenu::new(320, 240);
        m.init("v0.6.1 alpha");
        let _ = m.license_update(true, true);
        let action = m.license_update(false, true);
        let aname = match action {
            LicenseAction::Enable => "enable",
            LicenseAction::Disable => "disable",
            LicenseAction::OpenInvalid => "open_invalid",
        };
        let got = format!(
            "{}:{}{}{}",
            aname, m.host.active as i32, m.join.active as i32, m.options.active as i32
        );
        assert_eq!(sfield(glic[3], "args"), got, "license 3");
        checks += 1;
    }

    // 点击
    let gc = case_lines(&json, "click");
    let m = StartMenu::new(320, 240);
    for (i, id) in [2, 3, 4, 999, 5, 7].iter().enumerate() {
        let got = match m.button_clicked(*id) {
            MenuClick::SelectWorld => "select_world",
            MenuClick::JoinGame => "join_game",
            MenuClick::OptionsScreen => "options",
            MenuClick::BuyGame => "buy",
            MenuClick::None => "none",
        };
        assert_eq!(sfield(gc[i], "args"), got, "click {i}");
        checks += 1;
    }

    // 标题四边形
    let gt = case_lines(&json, "title");
    let m = StartMenu::new(320, 240);
    let mut t = Tesselator::new();
    let v = m.title_quad(&mut t, 64, 32);
    assert_eq!(v.len(), gt.len(), "title 顶点数");
    for (i, vert) in v.iter().enumerate() {
        assert_eq!(sfield(gt[i], "args"), vbits(vert), "title #{i}");
        checks += 1;
    }

    assert!(checks >= 15, "检查点过少: {checks}");
}

#[test]
fn options_uses_join_width() {
    // 源用 bJoin.width 计算 bOptions.x（两者宽度不同）
    let font = load_font();
    let mut m = StartMenu::new(320, 240);
    m.init("v0.6.1 alpha");
    m.setup_positions(&font);
    assert_eq!(m.options.x, (320 - 160) / 2);
    assert_ne!(m.options.x, (320 - 78) / 2);
}
