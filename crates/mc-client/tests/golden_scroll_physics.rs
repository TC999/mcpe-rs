//! 滚动面板拖拽物理对拍（PORT-CLIENT-030，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_scroll_physics_cases()）。

use mc_client::scrolling_pane::{IntRect, ScrollingPane, SF_HARD_LIMITS, SF_SHOW_SCROLLBAR};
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

fn make(flags: i32, n: i32) -> ScrollingPane {
    ScrollingPane::new(
        flags,
        IntRect {
            x: 10,
            y: 20,
            w: 200,
            h: 120,
        },
        IntRect {
            x: 0,
            y: 0,
            w: 24,
            h: 24,
        },
        0,
        n,
        IntRect::default(),
    )
}

fn digest(p: &ScrollingPane, tag: &str) -> String {
    format!(
        "{}:{}{}|{},{}|{},{}|{}",
        tag,
        p.tracking as i32,
        p.dragging as i32,
        bits(p.content_offset.0),
        bits(p.content_offset.1),
        bits(p.min_point.0),
        bits(p.min_point.1),
        p.highlight_id
    )
}

#[test]
fn golden_scroll_physics_matches_cpp() {
    let json = read_golden("gui/scroll_physics.json");
    let mut checks = 0usize;

    // 拖拽脚本
    let gd = case_lines(&json, "drag");
    let mut p = make(SF_SHOW_SCROLLBAR, 300);
    p.touches_began(60.0, 40.0, 100.0);
    assert_eq!(sfield(gd[0], "args"), digest(&p, "begin"), "drag 0");
    let r1 = p.touches_moved(60.0, 60.0, 110);
    assert_eq!(
        sfield(gd[1], "args"),
        format!("{}:{}", digest(&p, "move1"), r1 as i32),
        "drag 1"
    );
    let r2 = p.touches_moved(60.0, 90.0, 120);
    assert_eq!(
        sfield(gd[2], "args"),
        format!("{}:{}", digest(&p, "move2"), r2 as i32),
        "drag 2"
    );
    let r3 = p.touches_moved(60.0, 200.0, 130);
    assert_eq!(
        sfield(gd[3], "args"),
        format!("{}:{}", digest(&p, "move3"), r3 as i32),
        "drag 3"
    );
    checks += 4;

    // 小步移动（阈值）
    let gsm = case_lines(&json, "small");
    let mut q = make(SF_SHOW_SCROLLBAR, 300);
    q.touches_began(60.0, 40.0, 0.0);
    let s1 = q.touches_moved(61.0, 44.0, 10);
    assert_eq!(
        sfield(gsm[0], "args"),
        format!("{}:{}", digest(&q, "s1"), s1 as i32),
        "small 0"
    );
    let s2 = q.touches_moved(61.0, 80.0, 20);
    assert_eq!(
        sfield(gsm[1], "args"),
        format!("{}:{}", digest(&q, "s2"), s2 as i32),
        "small 1"
    );
    checks += 2;

    // 硬限制
    let gh = case_lines(&json, "hard");
    let mut p = make(SF_SHOW_SCROLLBAR | SF_HARD_LIMITS, 300);
    p.touches_began(60.0, 40.0, 100.0);
    p.touches_moved(60.0, 60.0, 110);
    p.touches_moved(60.0, 400.0, 120);
    assert_eq!(sfield(gh[0], "args"), digest(&p, "drag"), "hard");
    checks += 1;

    // 减速启动与步进
    let gdec = case_lines(&json, "decel");
    let mut p = make(SF_SHOW_SCROLLBAR, 300);
    p.touches_began(60.0, 40.0, 0.0);
    p.touches_moved(60.0, 60.0, 10);
    p.touches_moved(60.0, 200.0, 20);
    p.content_offset_before_decel = p.content_offset;
    let started = p.start_deceleration(false, 40.0);
    assert_eq!(
        sfield(gdec[0], "args"),
        format!(
            "{}:{},{}|{},{}",
            started as i32,
            bits(p.deceleration_velocity.0),
            bits(p.deceleration_velocity.1),
            bits(p.min_deceleration_point.0),
            bits(p.min_deceleration_point.1)
        ),
        "decel 0"
    );
    for (i, line) in gdec.iter().enumerate().skip(1) {
        p.step_deceleration(16, false);
        let got = format!(
            "{},{}|{},{}|{}",
            bits(p.content_offset.0),
            bits(p.content_offset.1),
            bits(p.deceleration_velocity.0),
            bits(p.deceleration_velocity.1),
            p.decelerating as i32
        );
        assert_eq!(sfield(line, "args"), got, "decel {i}");
        checks += 1;
    }
    checks += 1;

    // 强制减速与穿透
    let gf = case_lines(&json, "force");
    let mut p = make(SF_SHOW_SCROLLBAR, 300);
    p.adjust_content_size();
    p.min_point = (
        (p.size.w - p.adjusted_content_size.w) as f32,
        (p.size.h - p.adjusted_content_size.h) as f32,
    );
    p.set_content_offset(0.0, 50.0);
    p.start_time = 0.0;
    p.start_time_position = (0.0, 50.0);
    let started = p.start_deceleration(true, 15.0);
    assert_eq!(
        sfield(gf[0], "args"),
        format!(
            "{}:{},{}",
            started as i32,
            bits(p.deceleration_velocity.1),
            bits(p.penetration_deceleration)
        ),
        "force 0"
    );
    for (i, line) in gf.iter().enumerate().skip(1) {
        p.step_deceleration(16, false);
        let got = format!(
            "{},{}|{},{}",
            bits(p.content_offset.1),
            bits(p.deceleration_velocity.1),
            bits(p.max_deceleration_point.1),
            bits(p.min_deceleration_point.1)
        );
        assert_eq!(sfield(line, "args"), got, "force {i}");
        checks += 1;
    }
    checks += 1;

    // 穿透加速度分支
    let gf2 = case_lines(&json, "force2");
    let mut q2 = make(SF_SHOW_SCROLLBAR, 300);
    q2.adjust_content_size();
    q2.min_point = (
        (q2.size.w - q2.adjusted_content_size.w) as f32,
        (q2.size.h - q2.adjusted_content_size.h) as f32,
    );
    q2.set_content_offset(0.0, 50.0);
    q2.start_time = 0.0;
    q2.start_time_position = (0.0, 55.0);
    let st2 = q2.start_deceleration(true, 15.0);
    assert_eq!(
        sfield(gf2[0], "args"),
        format!("{}:{}", st2 as i32, bits(q2.deceleration_velocity.1)),
        "force2 0"
    );
    for (i, line) in gf2.iter().enumerate().skip(1) {
        q2.step_deceleration(16, false);
        let got = format!(
            "{},{}",
            bits(q2.content_offset.1),
            bits(q2.deceleration_velocity.1)
        );
        assert_eq!(sfield(line, "args"), got, "force2 {i}");
        checks += 1;
    }
    checks += 1;

    // 低速启动阈值
    let gss = case_lines(&json, "slow_start");
    let mut q3 = make(SF_SHOW_SCROLLBAR, 300);
    q3.adjust_content_size();
    q3.min_point = (
        (q3.size.w - q3.adjusted_content_size.w) as f32,
        (q3.size.h - q3.adjusted_content_size.h) as f32,
    );
    q3.set_content_offset(0.0, -0.4);
    q3.start_time = 0.0;
    q3.start_time_position = (0.0, 0.0);
    let st3 = q3.start_deceleration(false, 15.0);
    assert_eq!(
        sfield(gss[0], "args"),
        format!("{}:{}", st3 as i32, bits(q3.deceleration_velocity.1)),
        "slow_start"
    );
    checks += 1;

    // 吸附与选中
    let gs = case_lines(&json, "snap");
    let gsel = case_lines(&json, "select");
    let mut p = make(SF_SHOW_SCROLLBAR, 300);
    p.adjust_content_size();
    p.min_point = (
        (p.size.w - p.adjusted_content_size.w) as f32,
        (p.size.h - p.adjusted_content_size.h) as f32,
    );
    p.set_content_offset(0.0, 100.0);
    let snapped = p.snap_content_offset_to_bounds(false);
    assert_eq!(
        sfield(gs[0], "args"),
        format!("{}:{}", snapped as i32, bits(p.content_offset.1)),
        "snap"
    );
    checks += 1;

    p.touches_began(60.0, 40.0, 0.0);
    let near = p.touches_ended_select(60.0, 42.0).unwrap_or(-1);
    assert_eq!(sfield(gsel[0], "args"), near.to_string(), "select 0");
    let far = p.touches_ended_select(60.0, 60.0).unwrap_or(-1);
    assert_eq!(sfield(gsel[1], "args"), far.to_string(), "select 1");
    let mid = p.touches_ended_select(60.0, 45.5).unwrap_or(-1);
    assert_eq!(sfield(gsel[2], "args"), mid.to_string(), "select 2");
    p.touches_began(5.0, 5.0, 0.0);
    assert_eq!(
        sfield(gsel[3], "args"),
        p.highlight_id.to_string(),
        "select 3"
    );
    checks += 4;

    assert!(checks >= 15, "检查点过少: {checks}");
}
