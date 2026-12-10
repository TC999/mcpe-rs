//! HUD 总装与消息队列对拍（PORT-CLIENT-010，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_gui_frame_cases()）。

use mc_client::font::Font;
use mc_client::hud::{
    add_message, gui_tick, hud_render_steps, GuiMessage, GuiState, HudFrameInput,
};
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
fn golden_gui_frame_matches_cpp() {
    let json = read_golden("gui/gui_frame.json");
    let font = load_font();
    let mut checks = 0usize;

    // HUD 帧
    let frames: [(bool, bool, bool, i32); 6] = [
        (false, true, false, 0),
        (true, false, false, 0),
        (true, true, false, 0),
        (true, true, true, 0),
        (true, true, false, 50),
        (true, true, true, 50),
    ];
    let gf = case_lines(&json, "frame");
    for (i, c) in frames.iter().enumerate() {
        let input = HudFrameInput {
            has_level: c.0,
            has_player: c.1,
            can_hurt_player: c.2,
            sleep_timer: c.3,
            touchscreen: false,
            width: 640,
            height: 480,
            inv_gui_scale: 1.0 / 3.0,
        };
        let got = match hud_render_steps(&input) {
            None => "none".to_string(),
            Some(f) => format!(
                "{},{},{},{}|{}",
                f.screen_width,
                f.screen_height,
                f.y_slot,
                bits(f.blit_offset),
                f.steps.join(",")
            ),
        };
        assert_eq!(sfield(gf[i], "args"), got, "frame {i}");
        checks += 1;
    }

    // tick
    let mut g = GuiState {
        overlay_message_time: 2,
        messages: vec![GuiMessage {
            text: "hello".to_string(),
            ticks: 0,
        }],
        ..GuiState::default()
    };
    let gt = case_lines(&json, "tick");
    for (i, line) in gt.iter().enumerate().take(3) {
        let dropped = gui_tick(&mut g, i == 1);
        let got = format!(
            "{}:{}:{}:{}:{}:{}",
            dropped as i32,
            g.overlay_message_time,
            g.tick_count,
            bits(g.item_name_overlay_time),
            g.messages.len(),
            g.messages[0].ticks
        );
        assert_eq!(sfield(line, "args"), got, "tick {i}");
        checks += 1;
    }

    // add_message 折行
    let mut g = GuiState {
        max_message_width: 40,
        ..GuiState::default()
    };
    add_message(
        &mut g,
        &font,
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".to_string(),
    );
    let joined = g
        .messages
        .iter()
        .map(|m| format!("{}@{}", m.text, m.ticks))
        .collect::<Vec<_>>()
        .join(";");
    let gm = case_lines(&json, "add_message");
    assert_eq!(sfield(gm[0], "args"), joined, "add_message");
    checks += 1;

    // 30 条上限
    let mut g = GuiState {
        max_message_width: 1000,
        ..GuiState::default()
    };
    for i in 0..35 {
        add_message(&mut g, &font, format!("m{i}"));
    }
    let cap = case_lines(&json, "cap");
    assert_eq!(
        sfield(cap[0], "args"),
        format!(
            "{}:{}:{}",
            g.messages.len(),
            g.messages.first().unwrap().text,
            g.messages.first().unwrap().ticks
        ),
        "cap"
    );
    checks += 1;

    assert!(checks >= 11, "检查点过少: {checks}");
}

#[test]
fn hud_frame_requires_level_and_player() {
    let input = HudFrameInput {
        has_level: false,
        has_player: false,
        can_hurt_player: false,
        sleep_timer: 0,
        touchscreen: false,
        width: 640,
        height: 480,
        inv_gui_scale: 1.0 / 3.0,
    };
    assert!(hud_render_steps(&input).is_none());
}
