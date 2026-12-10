//! 屏幕组件层对拍（PORT-CLIENT-008，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_screen_comp_cases()）。

use mc_client::button::Button;
use mc_client::screen::{KeyAction, Screen, TextBox};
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

const KEY_ESC: i32 = 27;
const KEY_NEXT: i32 = 15;
const KEY_PREV: i32 = 14;
const KEY_OK: i32 = 28;
const LEFT: i32 = 0;

struct Harness {
    screen: Screen,
    lines: Vec<String>,
    checks: usize,
}

impl Harness {
    fn state(&self) -> String {
        let sel: String = self
            .screen
            .buttons
            .iter()
            .map(|b| if b.selected { '1' } else { '0' })
            .collect();
        let press: String = self
            .screen
            .buttons
            .iter()
            .map(|b| if b.currently_down { '1' } else { '0' })
            .collect();
        let focus: String = self
            .screen
            .text_boxes
            .iter()
            .map(|t| if t.focused { '1' } else { '0' })
            .collect();
        format!(
            "{}:{}:{}:{}:{}:{}",
            self.screen.tab_button_index,
            sel,
            self.screen.clicked_button.map(|v| v as i32).unwrap_or(-1),
            press,
            focus,
            ""
        )
    }

    fn emit(&mut self, tag: &str, action: i32, idx: i32) {
        let mut s = self.state();
        s.push_str(&format!("{action}:{idx}"));
        self.lines.push(format!("{tag}:{s}"));
    }

    fn key(&mut self, key: i32, touchscreen: bool) -> (i32, i32) {
        let a = self
            .screen
            .key_pressed(key, KEY_ESC, KEY_NEXT, KEY_PREV, KEY_OK, touchscreen);
        match a {
            KeyAction::None => (0, -1),
            KeyAction::CloseScreen => (1, -1),
            KeyAction::Activate(i) => (2, i as i32),
        }
    }
}

#[test]
fn golden_screen_components_match_cpp() {
    let json = read_golden("gui/screen_components.json");
    let expected: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == "events")
        .collect();

    let mut screen = Screen::new(320, 240);
    screen.buttons.push(Button::new(0, 10, 20, 100, 20, "Ok"));
    screen
        .buttons
        .push(Button::new(1, 10, 50, 100, 20, "Cancel"));
    let mut disabled = Button::new(2, 10, 80, 100, 20, "Disabled");
    disabled.elem.active = false;
    screen.buttons.push(disabled);
    screen.tab_buttons = vec![0, 1, 2];
    let mut tb = TextBox::new(0, 0, 0, 100, 20, "");
    tb.focused = true;
    screen.text_boxes.push(tb);

    let mut h = Harness {
        screen,
        lines: Vec::new(),
        checks: 0,
    };

    let (a, i) = h.key(KEY_NEXT, false);
    h.emit("next", a, i);
    let (a, i) = h.key(KEY_NEXT, false);
    h.emit("next", a, i);
    let (a, i) = h.key(KEY_NEXT, false);
    h.emit("next_wrap", a, i);
    let (a, i) = h.key(KEY_PREV, false);
    h.emit("prev_wrap", a, i);
    let (a, i) = h.key(KEY_OK, false);
    h.emit("ok_inactive", a, i);
    let (a, i) = h.key(KEY_PREV, false);
    h.emit("prev", a, i);
    let (a, i) = h.key(KEY_OK, false);
    h.emit("ok_active", a, i);
    let (a, i) = h.key(KEY_ESC, false);
    h.emit("esc", a, i);
    let (a, i) = h.key(KEY_NEXT, true);
    h.emit("touch_next", a, i);

    h.screen.mouse_clicked(15, 25, LEFT, LEFT);
    h.emit("click0", 0, -1);
    let act = h.screen.mouse_released(15, 25, LEFT, LEFT);
    h.emit(
        "release0",
        act.map(|v| v as i32).unwrap_or(-1),
        act.map(|v| v as i32).unwrap_or(-1),
    );

    h.screen.mouse_clicked(15, 55, LEFT, LEFT);
    h.emit("click1", 0, -1);
    let act = h.screen.mouse_released(200, 55, LEFT, LEFT);
    h.emit(
        "release_outside",
        act.map(|v| v as i32).unwrap_or(-1),
        act.map(|v| v as i32).unwrap_or(-1),
    );

    h.screen.mouse_clicked(15, 85, LEFT, LEFT);
    h.emit("click_inactive", 0, -1);
    let act = h.screen.mouse_released(15, 85, LEFT, LEFT);
    h.emit(
        "release_inactive",
        act.map(|v| v as i32).unwrap_or(-1),
        act.map(|v| v as i32).unwrap_or(-1),
    );

    h.screen.mouse_clicked(15, 55, LEFT, LEFT);
    h.emit("click1b", 0, -1);
    let act = h.screen.mouse_released(15, 55, 1, LEFT);
    h.emit(
        "release_wrong_button",
        act.map(|v| v as i32).unwrap_or(-1),
        act.map(|v| v as i32).unwrap_or(-1),
    );
    let act = h.screen.mouse_released(15, 55, LEFT, LEFT);
    h.emit(
        "release1",
        act.map(|v| v as i32).unwrap_or(-1),
        act.map(|v| v as i32).unwrap_or(-1),
    );

    h.screen.lost_focus();
    h.emit("lost_focus", 0, -1);

    assert_eq!(h.lines.len(), expected.len(), "事件数");
    for (k, line) in h.lines.iter().enumerate() {
        assert_eq!(sfield(expected[k], "args"), line, "event #{k}");
        h.checks += 1;
    }
    assert!(h.checks > 15, "检查点过少: {}", h.checks);
}

#[test]
fn tab_navigation_wraps() {
    let mut s = Screen::new(320, 240);
    s.buttons.push(Button::new(0, 0, 0, 10, 10, "a"));
    s.buttons.push(Button::new(1, 0, 0, 10, 10, "b"));
    s.tab_buttons = vec![0, 1];
    assert_eq!(
        s.key_pressed(KEY_PREV, KEY_ESC, KEY_NEXT, KEY_PREV, KEY_OK, false),
        KeyAction::None
    );
    assert_eq!(s.tab_button_index, 1);
    assert!(s.buttons[1].selected);
    assert_eq!(
        s.key_pressed(KEY_NEXT, KEY_ESC, KEY_NEXT, KEY_PREV, KEY_OK, false),
        KeyAction::None
    );
    assert_eq!(s.tab_button_index, 0);
    assert!(s.buttons[0].selected);
}
