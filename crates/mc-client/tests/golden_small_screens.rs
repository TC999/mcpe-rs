//! 小型屏幕组对拍（PORT-CLIENT-017，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_small_screens_cases()）。

use mc_client::font::Font;
use mc_client::hud::GuiState;
use mc_client::small_screens::{
    chat_render, ChatOutcome, InBedClick, InBedScreen, ProgressScreen, ProgressTick,
};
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
fn golden_small_screens_matches_cpp() {
    let json = read_golden("gui/small_screens.json");
    let font = load_font();
    let mut checks = 0usize;

    // InBed 布局
    let gi = case_lines(&json, "inbed");
    for (i, touch) in [false, true].iter().enumerate() {
        let mut s = InBedScreen::new(320, 240, *touch);
        s.setup_positions();
        let got = format!(
            "{}:{}:{},{}:{}x{}",
            s.wake.id, s.wake.msg, s.wake.x, s.wake.y, s.wake.width, s.wake.height
        );
        assert_eq!(sfield(gi[i], "args"), got, "inbed {i}");
        checks += 1;
    }
    let gic = case_lines(&json, "inbed_click");
    let s = InBedScreen::new(320, 240, false);
    assert_eq!(
        sfield(gic[0], "args"),
        match s.button_clicked(1) {
            InBedClick::LeaveBed => "leave_bed",
            InBedClick::None => "none",
        }
    );
    assert_eq!(
        sfield(gic[1], "args"),
        match s.button_clicked(9) {
            InBedClick::LeaveBed => "leave_bed",
            InBedClick::None => "none",
        }
    );
    checks += 2;

    // Progress 帧
    let gp = case_lines(&json, "progress");
    let cases = [(-1, 0, 0.0f32), (0, 1, 0.7), (50, 0, 1.3), (100, 1, 2.0)];
    for (i, (pct, sid, t)) in cases.iter().enumerate() {
        let p = ProgressScreen::new(320, 240);
        let mut tess = Tesselator::new();
        let frame = p
            .render(&mut tess, &font, false, *pct, *sid, "Building terrain", *t)
            .expect("应有帧");
        let (sn, sx) = frame
            .spinner
            .map(|(n, x, _)| (n as i32, x))
            .unwrap_or((-1, 0));
        let got = format!(
            "{}|{},{}|{},{}|{},{}",
            frame.steps.join(","),
            frame.title_x,
            frame.title_y,
            frame.status_x,
            frame.status_y,
            sn,
            sx
        );
        assert_eq!(sfield(gp[i], "args"), got, "progress {i}");
        checks += 1;
        if i == 2 {
            check_verts(&json, "progress_dirt", &frame.dirt, &mut checks);
            check_verts(&json, "progress_bar", &frame.bar, &mut checks);
        }
    }

    // Progress tick
    let gpt = case_lines(&json, "progress_tick");
    for (i, (ticks, sid)) in [(199, 0), (200, 0), (200, 1), (201, 0)].iter().enumerate() {
        let mut p = ProgressScreen::new(320, 240);
        let mut act = "none";
        for _ in 0..*ticks {
            if p.tick(*sid) == ProgressTick::Disconnect {
                act = "disconnect";
            }
        }
        assert_eq!(sfield(gpt[i], "args"), act, "progress_tick {i}");
        checks += 1;
    }

    // Chat
    let gc = case_lines(&json, "chat");
    let mut gui = GuiState::default();
    let cases: [(i32, Option<Vec<String>>); 4] = [
        (-1, None),
        (0, None),
        (1, Some(vec![String::new()])),
        (1, Some(vec!["hello".to_string()])),
    ];
    for (i, (status, input)) in cases.iter().enumerate() {
        let (outcome, added) = chat_render(*status, input.as_deref(), &mut gui, &font);
        let got = format!(
            "{}:{}",
            match outcome {
                ChatOutcome::Idle => "idle",
                ChatOutcome::Close => "close",
            },
            added.unwrap_or_else(|| "-".to_string())
        );
        assert_eq!(sfield(gc[i], "args"), got, "chat {i}");
        checks += 1;
    }

    assert!(checks >= 15, "检查点过少: {checks}");
}

#[test]
fn level_generated_skips_progress() {
    let font = load_font();
    let p = ProgressScreen::new(320, 240);
    let mut t = Tesselator::new();
    assert!(p
        .render(&mut t, &font, true, 50, 0, "Building terrain", 0.0)
        .is_none());
}

#[test]
fn spinner_cycles_every_four() {
    let font = load_font();
    let p = ProgressScreen::new(320, 240);
    let mut seen = Vec::new();
    for k in 0..8 {
        let mut t = Tesselator::new();
        let time_s = k as f32 * 0.2;
        let f = p
            .render(&mut t, &font, false, 10, 0, "x", time_s)
            .expect("帧");
        seen.push(f.spinner.expect("应有 spinner").0);
    }
    assert_eq!(seen, vec![0, 1, 2, 3, 0, 1, 2, 3]);
}
