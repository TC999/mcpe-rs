//! 暂停菜单对拍（PORT-CLIENT-014，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_pause_menu_cases()）。

use mc_client::pause_menu::{
    init, server_visibility_text, title_text, PauseClick, OPTION_BUTTON_ID,
};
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

fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

fn buttons_str(m: &mc_client::pause_menu::PauseMenu) -> String {
    let mut s = String::new();
    for (k, b) in m.buttons.iter().enumerate() {
        if k > 0 {
            s.push('|');
        }
        s.push_str(&format!(
            "{}:{}:{}:{}:{}",
            b.id, b.msg, b.width, b.height, b.is_option as i32
        ));
    }
    s.push_str("|tabs:");
    for (k, idx) in m.tab_indices.iter().enumerate() {
        if k > 0 {
            s.push(',');
        }
        s.push_str(&idx.to_string());
    }
    s
}

#[test]
fn golden_pause_menu_matches_cpp() {
    let json = read_golden("gui/pause_menu.json");
    let mut checks = 0usize;

    // 构造组合
    let gi = case_lines(&json, "init");
    let cases = [
        (false, false, false),
        (false, true, false),
        (true, true, false),
        (false, true, true),
    ];
    for (i, (touch, raknet, server)) in cases.iter().enumerate() {
        let m = init(320, 240, false, *touch, *raknet, *server);
        assert_eq!(sfield(gi[i], "args"), buttons_str(&m), "init {i}");
        checks += 1;
    }

    // 布局
    let gl = case_lines(&json, "layout");
    let mut m = init(320, 240, false, false, true, false);
    m.setup_positions();
    let s = m
        .buttons
        .iter()
        .map(|b| format!("{}:{},{}:{}x{}", b.id, b.x, b.y, b.width, b.height))
        .collect::<Vec<_>>()
        .join("|");
    assert_eq!(sfield(gl[0], "args"), s, "layout");
    checks += 1;

    // 点击
    let gc = case_lines(&json, "click");
    let m = init(320, 240, false, false, true, false);
    for (i, id) in [1, 2, 3, 4, OPTION_BUTTON_ID, 7].iter().enumerate() {
        let got = match m.button_clicked(*id) {
            PauseClick::CloseScreen => "close",
            PauseClick::LeaveGame => "leave_game",
            PauseClick::LeaveGameSaveLocal => "leave_game_save_local",
            PauseClick::ToggleServerVisibility => "toggle_server_visibility",
            PauseClick::ToggleOption => "toggle_option",
            PauseClick::None => "none",
        };
        assert_eq!(sfield(gc[i], "args"), got, "click {i}");
        checks += 1;
    }

    // 服务器文案
    let gs = case_lines(&json, "server_text");
    assert_eq!(sfield(gs[0], "args"), server_visibility_text(true));
    assert_eq!(sfield(gs[1], "args"), server_visibility_text(false));
    checks += 2;

    // 标题
    let gt = case_lines(&json, "title");
    let (text, x, y) = title_text(320);
    let mut m2 = init(320, 240, false, false, true, false);
    m2.tick();
    let got = format!("{x}:{y}:{}", m2.visible_time);
    assert_eq!(sfield(gt[0], "args"), got, "title");
    assert_eq!(text, "Game menu");
    checks += 1;

    assert!(checks >= 12, "检查点过少: {checks}");
}

#[test]
fn touch_buttons_are_smaller() {
    let touch = init(320, 240, false, true, true, false);
    assert_eq!((touch.buttons[0].width, touch.buttons[0].height), (66, 26));
    let desk = init(320, 240, false, false, true, false);
    assert_eq!((desk.buttons[0].width, desk.buttons[0].height), (200, 24));
    // 选项按钮始终 26x20
    assert_eq!(desk.buttons[2].width, 26);
    assert_eq!(desk.buttons[2].height, 20);
}
