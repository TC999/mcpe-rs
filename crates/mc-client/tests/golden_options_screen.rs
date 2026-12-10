//! 选项屏幕对拍（PORT-CLIENT-021，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_options_screen_cases()）。

use mc_client::options_screen::{OptionsClick, OptionsScreen};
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

#[test]
fn golden_options_screen_matches_cpp() {
    let json = read_golden("gui/options_screen.json");
    let mut checks = 0usize;

    // 装配
    let s = OptionsScreen::new(320, 240);
    let cats = s
        .categories
        .iter()
        .map(|c| format!("{}:{}x{}", c.id, c.width, c.height))
        .collect::<Vec<_>>()
        .join(",");
    let got = format!(
        "{}:{}x{}|{}:{}x{}|{}|panes={}",
        s.header.id,
        s.header.width,
        s.header.height,
        s.close.id,
        s.close.width,
        s.close.height,
        cats,
        s.panes.len()
    );
    assert_eq!(
        sfield(case_lines(&json, "compose")[0], "args"),
        got,
        "compose"
    );
    checks += 1;

    // 布局
    let gl = case_lines(&json, "layout");
    for (k, (w, h)) in [(320, 240), (480, 320)].iter().enumerate() {
        let mut s = OptionsScreen::new(*w, *h);
        s.setup_positions();
        let cats = s
            .categories
            .iter()
            .map(|c| format!("{},{}", c.x, c.y))
            .collect::<Vec<_>>()
            .join(";");
        let pane = &s.panes[0];
        let group = &pane.groups[0];
        let item = &group.items[0];
        let got = format!(
            "close={},{} header={},{},{}x{} cats={}|pane0={},{},{}x{}|group={},{},{}x{}|item={},{},{}x{}",
            s.close.x,
            s.close.y,
            s.header.x,
            s.header.y,
            s.header.width,
            s.header.height,
            cats,
            pane.x,
            pane.y,
            pane.width,
            pane.height,
            group.x,
            group.y,
            group.width,
            group.height,
            item.x,
            item.y,
            item.width,
            item.height
        );
        assert_eq!(sfield(gl[k], "args"), got, "layout {k}");
        checks += 1;
    }

    // 分类选择
    let gs = case_lines(&json, "select");
    for (k, idx) in [0usize, 2, 3].iter().enumerate() {
        let mut s = OptionsScreen::new(320, 240);
        s.select_category(*idx);
        let mask: String = s
            .categories
            .iter()
            .map(|c| if c.selected { '1' } else { '0' })
            .collect();
        assert_eq!(sfield(gs[k], "args"), format!("{mask}:{idx}"), "select {k}");
        assert_eq!(s.current_pane, Some(*idx));
        checks += 1;
    }

    // 点击
    let gc = case_lines(&json, "click");
    let s = OptionsScreen::new(320, 240);
    for (k, id) in [1, 2, 5, 7, 0].iter().enumerate() {
        let got = match s.button_clicked(*id) {
            OptionsClick::Close => "close".to_string(),
            OptionsClick::Category(i) => format!("category:{i}"),
            OptionsClick::None => "none".to_string(),
        };
        assert_eq!(sfield(gc[k], "args"), got, "click {k}");
        checks += 1;
    }

    assert!(checks >= 11, "检查点过少: {checks}");
}
