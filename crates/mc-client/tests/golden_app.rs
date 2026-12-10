//! 应用主循环与屏幕栈对拍（PORT-CLIENT-009，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_app_cases()）。

use mc_client::app::{AppState, ScreenFlags, SetScreenOutcome};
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

fn outcome_str(st: &AppState, out: SetScreenOutcome) -> String {
    let has_screen = st.screen.is_some() as i32;
    let has_sched = st.has_scheduled_screen as i32;
    match out {
        SetScreenOutcome::Scheduled => {
            format!("scheduled:0:-1:-1:0:0:{has_screen}:{has_sched}")
        }
        SetScreenOutcome::Ignored => format!("ignored:0:-1:-1:0:0:{has_screen}:{has_sched}"),
        SetScreenOutcome::Replace {
            removed,
            init_size,
            save_level,
            grab_mouse,
        } => {
            let (iw, ih) = init_size.unwrap_or((-1, -1));
            format!(
                "replace:{}:{}:{}:{}:{}:{has_screen}:{has_sched}",
                removed as i32, iw, ih, save_level as i32, grab_mouse as i32
            )
        }
    }
}

#[test]
fn golden_app_matches_cpp() {
    let json = read_golden("client/app.json");
    let mut checks = 0usize;
    let g = case_lines(&json, "set");

    let mut st = AppState::default();

    // 1) 无关卡 + 无目标 → STARTMENU
    let out = st.set_screen(None);
    assert_eq!(sfield(g[0], "args"), outcome_str(&st, out), "set 0");
    checks += 1;

    // 2) 错误屏幕被忽略
    let err = ScreenFlags {
        is_error: true,
        ..ScreenFlags::default()
    };
    let out = st.set_screen(Some(err));
    assert_eq!(sfield(g[1], "args"), outcome_str(&st, out), "set 1");
    checks += 1;

    // 3) 关卡存在 + 游戏内屏幕 → 保存
    st.level_present = true;
    let out = st.set_screen(Some(ScreenFlags::default()));
    assert_eq!(sfield(g[2], "args"), outcome_str(&st, out), "set 2");
    checks += 1;

    // 4) 设置为空 + 有 level → grab
    let out = st.set_screen(None);
    assert_eq!(sfield(g[3], "args"), outcome_str(&st, out), "set 3");
    checks += 1;

    // 5) 屏幕回调中调度
    st.screen_mutex = true;
    let out = st.set_screen(Some(ScreenFlags::default()));
    st.screen_mutex = false;
    assert_eq!(sfield(g[4], "args"), outcome_str(&st, out), "set 4");
    checks += 1;

    // 6) tickInput 消费调度
    let gc = case_lines(&json, "consume");
    let r = st.tick_input_screen_branch();
    let expect = match r {
        None => "none".to_string(),
        Some(SetScreenOutcome::Replace {
            removed,
            init_size,
            save_level,
            grab_mouse,
        }) => {
            let (iw, ih) = init_size.unwrap_or((-1, -1));
            format!(
                "consume:replace:{}:{}:{}:{}:{}",
                removed as i32, iw, ih, save_level as i32, grab_mouse as i32
            )
        }
        Some(SetScreenOutcome::Scheduled) => "consume:scheduled".to_string(),
        Some(SetScreenOutcome::Ignored) => "consume:ignored".to_string(),
    };
    assert_eq!(sfield(gc[0], "args"), expect, "consume 0");
    checks += 1;
    assert_eq!(
        sfield(gc[1], "args"),
        format!(
            "after:{}:{}",
            st.screen.is_some() as i32,
            st.has_scheduled_screen as i32
        ),
        "consume 1"
    );
    checks += 1;
    assert_eq!(
        sfield(gc[2], "args"),
        st.tick_input_screen_branch().map(|_| "?").unwrap_or("none"),
        "consume 2"
    );
    checks += 1;

    // 5b) 无关卡但游戏内屏幕 → 不保存
    st.level_present = false;
    let out = st.set_screen(Some(ScreenFlags::default()));
    assert_eq!(sfield(g[5], "args"), outcome_str(&st, out), "set 5");
    st.level_present = true;
    checks += 1;

    // 6b) 已有屏幕 → 调度 → 消费
    let gc2 = case_lines(&json, "consume2");
    let _ = st.set_screen(Some(ScreenFlags::default()));
    st.screen_mutex = true;
    let _ = st.set_screen(Some(ScreenFlags::default()));
    st.screen_mutex = false;
    let r = st.tick_input_screen_branch();
    let expect = match r {
        None => "none".to_string(),
        Some(SetScreenOutcome::Replace {
            removed,
            init_size,
            save_level,
            grab_mouse,
        }) => {
            let (iw, ih) = init_size.unwrap_or((-1, -1));
            format!(
                "consume:replace:{}:{}:{}:{}:{}",
                removed as i32, iw, ih, save_level as i32, grab_mouse as i32
            )
        }
        Some(SetScreenOutcome::Scheduled) => "consume:scheduled".to_string(),
        Some(SetScreenOutcome::Ignored) => "consume:ignored".to_string(),
    };
    assert_eq!(sfield(gc2[0], "args"), expect, "consume2 0");
    checks += 1;
    assert_eq!(
        sfield(gc2[1], "args"),
        format!(
            "after:{}:{}",
            st.screen.is_some() as i32,
            st.has_scheduled_screen as i32
        ),
        "consume2 1"
    );
    checks += 1;

    // 7) tick 步骤
    struct TickCase {
        level: bool,
        player: bool,
        pause: bool,
        generating: bool,
        signaled: bool,
        screen: bool,
        render_behind: bool,
        n_tick: i32,
        max_tick: i32,
    }
    let cases = [
        TickCase {
            level: true,
            player: true,
            pause: false,
            generating: false,
            signaled: true,
            screen: false,
            render_behind: true,
            n_tick: 1,
            max_tick: 1,
        },
        TickCase {
            level: true,
            player: true,
            pause: false,
            generating: false,
            signaled: true,
            screen: true,
            render_behind: false,
            n_tick: 1,
            max_tick: 1,
        },
        TickCase {
            level: true,
            player: false,
            pause: false,
            generating: false,
            signaled: true,
            screen: true,
            render_behind: true,
            n_tick: 1,
            max_tick: 1,
        },
        TickCase {
            level: true,
            player: true,
            pause: true,
            generating: false,
            signaled: true,
            screen: false,
            render_behind: true,
            n_tick: 1,
            max_tick: 1,
        },
        TickCase {
            level: true,
            player: true,
            pause: false,
            generating: true,
            signaled: true,
            screen: false,
            render_behind: true,
            n_tick: 1,
            max_tick: 1,
        },
        TickCase {
            level: false,
            player: false,
            pause: false,
            generating: false,
            signaled: false,
            screen: false,
            render_behind: true,
            n_tick: 1,
            max_tick: 1,
        },
        TickCase {
            level: true,
            player: true,
            pause: false,
            generating: false,
            signaled: true,
            screen: false,
            render_behind: true,
            n_tick: 0,
            max_tick: 1,
        },
    ];
    let gt = case_lines(&json, "tick");
    for (i, c) in cases.iter().enumerate() {
        let mut t = AppState {
            level_present: c.level,
            player_present: c.player,
            pause: c.pause,
            is_generating_level: c.generating,
            signaled_generating_finished: c.signaled,
            screen: if c.screen {
                Some(ScreenFlags {
                    render_game_behind: c.render_behind,
                    ..ScreenFlags::default()
                })
            } else {
                None
            },
            ..AppState::default()
        };
        let steps = t.tick_steps(c.n_tick, c.max_tick);
        assert_eq!(sfield(gt[i], "args"), steps.join(","), "tick {i}");
        checks += 1;
    }

    // 8) 死亡屏幕步骤
    let mut t = AppState {
        player_present: true,
        player_health: 0,
        level_present: true,
        ..AppState::default()
    };
    let steps = t.tick_steps(1, 1);
    assert_eq!(sfield(gt[7], "args"), steps[0], "tick death");
    checks += 1;

    assert!(checks >= 15, "检查点过少: {checks}");
}
