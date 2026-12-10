//! 屏幕工厂对拍（PORT-CLIENT-012，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_screen_chooser_cases()）。

use mc_client::app::{AppState, SetScreenOutcome};
use mc_client::screens::{chooser_set_screen, create_screen, ScreenId};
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

const IDS: [ScreenId; 7] = [
    ScreenId::None,
    ScreenId::StartMenu,
    ScreenId::JoinGame,
    ScreenId::Pause,
    ScreenId::PausePrev,
    ScreenId::SelectWorld,
    ScreenId::BlockSelection,
];

#[test]
fn golden_screen_chooser_matches_cpp() {
    let json = read_golden("gui/screen_chooser.json");
    let mut checks = 0usize;

    // 工厂表（非触摸 7 + 触摸 7，顺序同 C++：touch 外层）
    let gf = case_lines(&json, "factory");
    let mut idx = 0usize;
    for touch in [false, true] {
        for id in IDS {
            let kind = create_screen(id, touch);
            let name = kind.map(|k| k.name()).unwrap_or("none");
            assert_eq!(sfield(gf[idx], "args"), name, "factory {idx}");
            idx += 1;
            checks += 1;
        }
    }

    // 标志
    let gflag = case_lines(&json, "flags");
    let kinds = [
        mc_client::screens::ScreenKind::StartMenu,
        mc_client::screens::ScreenKind::TouchStartMenu,
        mc_client::screens::ScreenKind::SelectWorld,
        mc_client::screens::ScreenKind::TouchSelectWorld,
        mc_client::screens::ScreenKind::JoinGame,
        mc_client::screens::ScreenKind::TouchJoinGame,
        mc_client::screens::ScreenKind::Pause(false),
        mc_client::screens::ScreenKind::Pause(true),
        mc_client::screens::ScreenKind::BlockSelection,
        mc_client::screens::ScreenKind::TouchBlockSelection,
    ];
    for (i, k) in kinds.iter().enumerate() {
        let f = k.flags();
        let got = format!(
            "{}:{}:{}",
            f.is_error as i32, f.is_in_game as i32, f.render_game_behind as i32
        );
        assert_eq!(sfield(gflag[i], "args"), got, "flags {i}");
        checks += 1;
    }

    // 接到 AppState
    let ga = case_lines(&json, "attach");
    let seq = [
        (ScreenId::None, false, false),
        (ScreenId::StartMenu, false, false),
        (ScreenId::Pause, true, true),
        (ScreenId::PausePrev, false, true),
        (ScreenId::None, true, false),
        (ScreenId::None, false, true),
    ];
    let mut st = AppState::default();
    for (i, (id, touch, level)) in seq.iter().enumerate() {
        st.level_present = *level;
        let (kind, out) = chooser_set_screen(&mut st, *id, *touch);
        let name = kind.map(|k| k.name()).unwrap_or("none");
        let got = match out {
            SetScreenOutcome::Replace {
                removed,
                init_size,
                save_level,
                grab_mouse,
            } => {
                let (iw, ih) = init_size.unwrap_or((-1, -1));
                format!(
                    "{name}:replace:{}:{}:{}:{}:{}:{}:{}",
                    removed as i32,
                    iw,
                    ih,
                    save_level as i32,
                    grab_mouse as i32,
                    st.screen.is_some() as i32,
                    st.has_scheduled_screen as i32
                )
            }
            SetScreenOutcome::Scheduled => format!("{name}:scheduled"),
            SetScreenOutcome::Ignored => format!("{name}:ignored"),
        };
        assert_eq!(sfield(ga[i], "args"), got, "attach {i}");
        checks += 1;
    }

    assert!(checks >= 20, "检查点过少: {checks}");
}

#[test]
fn pause_prev_selects_previous_flag() {
    let a = create_screen(ScreenId::Pause, false).unwrap();
    let b = create_screen(ScreenId::PausePrev, false).unwrap();
    assert_eq!(a.name(), "Pause(false)");
    assert_eq!(b.name(), "Pause(true)");
    assert_eq!(create_screen(ScreenId::None, true), None);
}
