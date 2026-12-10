//! 确认对话框与断线屏对拍（PORT-CLIENT-022，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_confirm_cases()）。

use mc_client::confirm_screen::{
    delete_world_post_result, delete_world_titles, ConfirmScreen, DeleteResult, DisconnectionScreen,
};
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

fn load_font() -> Font {
    let png = std::fs::read(workspace_root().join("assets/font/default.png")).expect("字体 PNG");
    let tex = decode_png(&png).expect("解码字体");
    let mut f = Font::new();
    f.init(&tex);
    f
}

#[test]
fn golden_confirm_matches_cpp() {
    let json = read_golden("gui/confirm.json");
    let font = load_font();
    let mut checks = 0usize;

    // 布局（桌面/触摸）
    let gl = case_lines(&json, "confirm_layout");
    for (t, touch) in [false, true].iter().enumerate() {
        let mut s = ConfirmScreen::new(320, 240, "a", "b", 0, *touch);
        s.setup_positions();
        let got = format!(
            "0:{},{}:{}x{}|1:{},{}:{}x{}",
            s.yes_button.x,
            s.yes_button.y,
            s.yes_button.width,
            s.yes_button.height,
            s.no_button.x,
            s.no_button.y,
            s.no_button.width,
            s.no_button.height
        );
        assert_eq!(sfield(gl[t], "args"), got, "layout {t}");
        checks += 1;
    }

    // 删除世界确认的标题顶点
    let (t1, t2) = delete_world_titles("My World");
    let s = ConfirmScreen::with_texts(320, 240, &t1, &t2, "Delete", "Cancel", 0, false);
    let mut tess = Tesselator::new();
    let v = s.title_vertices(&font, &mut tess);
    let g = case_lines(&json, "confirm_titles");
    assert_eq!(v.len(), g.len(), "confirm_titles 顶点数");
    for (i, vert) in v.iter().enumerate() {
        assert_eq!(sfield(g[i], "args"), vbits(vert), "confirm_titles #{i}");
        checks += 1;
    }

    // 回调
    let gc = case_lines(&json, "confirm_click");
    assert_eq!(
        sfield(gc[0], "args"),
        format!("post:{}", s.button_clicked(0) as i32)
    );
    assert_eq!(
        sfield(gc[1], "args"),
        format!("post:{}", s.button_clicked(1) as i32)
    );
    checks += 2;

    let gb = case_lines(&json, "confirm_back");
    let back_up = s.handle_back_event(false);
    let back_down = s.handle_back_event(true);
    assert_eq!(
        sfield(gb[0], "args"),
        match back_up {
            Some(v) => format!("post:{}", v as i32),
            None => "none".to_string(),
        }
    );
    assert_eq!(
        sfield(gb[1], "args"),
        match back_down {
            Some(v) => format!("post:{}", v as i32),
            None => "none".to_string(),
        }
    );
    checks += 2;

    // 删除结果与标题
    let gd = case_lines(&json, "delete");
    assert_eq!(
        sfield(gd[0], "args"),
        match delete_world_post_result(true) {
            DeleteResult::DeleteAndBack => "delete_and_back",
            DeleteResult::Back => "back",
        }
    );
    assert_eq!(
        sfield(gd[1], "args"),
        match delete_world_post_result(false) {
            DeleteResult::DeleteAndBack => "delete_and_back",
            DeleteResult::Back => "back",
        }
    );
    checks += 2;
    assert_eq!(
        sfield(case_lines(&json, "delete_titles")[0], "args"),
        format!("{t1}|{t2}")
    );
    checks += 1;

    // 断线屏
    let d = DisconnectionScreen::new(320, 240, "Could not connect to server. Try again.");
    assert_eq!(
        sfield(case_lines(&json, "disconnect_layout")[0], "args"),
        format!(
            "{}:{}:{},{}:{}x{}",
            d.back.id, d.back.msg, d.back.x, d.back.y, d.back.width, d.back.height
        )
    );
    let (mx, my) = d.message_pos(&font);
    assert_eq!(
        sfield(case_lines(&json, "disconnect_msg")[0], "args"),
        format!("{mx},{my}")
    );
    let gdc = case_lines(&json, "disconnect_click");
    assert_eq!(
        sfield(gdc[0], "args"),
        if d.button_clicked(1) { "leave" } else { "none" }
    );
    assert_eq!(
        sfield(gdc[1], "args"),
        if d.button_clicked(0) { "leave" } else { "none" }
    );
    checks += 4;

    assert!(checks > 100, "检查点过少: {checks}");
}
