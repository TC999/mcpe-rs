//! 单帧编排对拍（PORT-CLIENT-018，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_frame_cases()）。

use mc_client::app::ScreenFlags;
use mc_client::frame::{render_frame, FrameInput, FrameState};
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

fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

#[derive(Clone, Copy)]
struct Case {
    hide_gui: bool,
    has_screen: bool,
    render_behind: bool,
    pass_events: bool,
    level_gen: bool,
    in_game: bool,
    touch: bool,
    pointer: bool,
    invert: bool,
    keep_pic: i32,
}

#[test]
fn golden_frame_matches_cpp() {
    let json = read_golden("client/frame.json");
    let gf = case_lines(&json, "frame");
    let cases = [
        Case {
            hide_gui: false,
            has_screen: false,
            render_behind: true,
            pass_events: false,
            level_gen: true,
            in_game: true,
            touch: false,
            pointer: false,
            invert: false,
            keep_pic: -1,
        },
        Case {
            hide_gui: true,
            has_screen: false,
            render_behind: true,
            pass_events: false,
            level_gen: true,
            in_game: true,
            touch: false,
            pointer: false,
            invert: false,
            keep_pic: -1,
        },
        Case {
            hide_gui: false,
            has_screen: true,
            render_behind: false,
            pass_events: false,
            level_gen: true,
            in_game: true,
            touch: false,
            pointer: false,
            invert: false,
            keep_pic: -1,
        },
        Case {
            hide_gui: false,
            has_screen: true,
            render_behind: true,
            pass_events: true,
            level_gen: true,
            in_game: true,
            touch: false,
            pointer: false,
            invert: false,
            keep_pic: -1,
        },
        Case {
            hide_gui: false,
            has_screen: false,
            render_behind: true,
            pass_events: false,
            level_gen: true,
            in_game: true,
            touch: false,
            pointer: false,
            invert: false,
            keep_pic: 0,
        },
        Case {
            hide_gui: false,
            has_screen: true,
            render_behind: true,
            pass_events: false,
            level_gen: false,
            in_game: false,
            touch: false,
            pointer: false,
            invert: false,
            keep_pic: -1,
        },
        Case {
            hide_gui: false,
            has_screen: false,
            render_behind: true,
            pass_events: false,
            level_gen: true,
            in_game: true,
            touch: true,
            pointer: false,
            invert: false,
            keep_pic: -1,
        },
        Case {
            hide_gui: false,
            has_screen: false,
            render_behind: true,
            pass_events: false,
            level_gen: true,
            in_game: true,
            touch: true,
            pointer: true,
            invert: false,
            keep_pic: -1,
        },
        Case {
            hide_gui: false,
            has_screen: false,
            render_behind: true,
            pass_events: false,
            level_gen: true,
            in_game: true,
            touch: false,
            pointer: false,
            invert: true,
            keep_pic: -1,
        },
        Case {
            hide_gui: false,
            has_screen: false,
            render_behind: true,
            pass_events: false,
            level_gen: true,
            in_game: true,
            touch: false,
            pointer: false,
            invert: false,
            keep_pic: -1,
        },
    ];

    let mut checks = 0usize;
    for (i, c) in cases.iter().enumerate() {
        let mut st = FrameState {
            rot_x_last: 0.75,
            rot_y_last: -0.25,
            last_tick_t: 0.5,
            ..FrameState::default()
        };
        let mut input = FrameInput {
            a: 0.5,
            tick: if i == 9 { 2.5 } else { 2.0 },
            mouse_xd: 0.3,
            mouse_yd: -0.2,
            hide_gui: c.hide_gui,
            level_generated: c.level_gen,
            keep_pic: c.keep_pic,
            touchscreen: c.touch,
            invert_y_mouse: c.invert,
            screen: if c.has_screen {
                Some(ScreenFlags {
                    is_in_game: c.in_game,
                    render_game_behind: c.render_behind,
                    pass_events: c.pass_events,
                    ..ScreenFlags::default()
                })
            } else {
                None
            },
            ..FrameInput::default()
        };
        if c.pointer {
            input.touch_pointer = Some((300.6, 150.9));
        }
        let plan = render_frame(&mut st, &input);
        let (turn_flag, tx, ty) = match plan.turn {
            Some((x, y)) => (1, bits(x), bits(y)),
            None => (0, bits(0.0), bits(0.0)),
        };
        let got = format!(
            "{}|{}:{}:{}|{},{}|{}{}{}|{}|{}:{}",
            plan.steps.join(","),
            turn_flag,
            tx,
            ty,
            plan.x_mouse,
            plan.y_mouse,
            plan.has_cleared_color_buffer as i32,
            plan.has_setup_gui_screen as i32,
            plan.use_screen_scissor as i32,
            plan.sleep_ms,
            bits(st.rot_x),
            bits(st.rot_y)
        );
        assert_eq!(sfield(gf[i], "args"), got, "frame {i}");
        checks += 1;
    }
    assert!(checks >= 9, "检查点过少: {checks}");
}

#[test]
fn sensitivity_curve() {
    let mut st = FrameState::default();
    let input = FrameInput {
        sensitivity: 1.0,
        mouse_xd: 1.0,
        ..FrameInput::default()
    };
    let _ = render_frame(&mut st, &input);
    // ss = 0.8, sens = 0.512*8 = 4.096, xo = 4.096*4 = 16.384
    assert!((st.rot_x - 16.384).abs() < 1e-4);
}
