//! 世界列表 Tween 对拍（PORT-CLIENT-026，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_world_list_cases()）。

use mc_client::world_list::{quadratic_in_out, WorldList};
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

fn make() -> WorldList {
    let mut w = WorldList::new(320, 240);
    w.base.num_items = 3;
    w.base.y0 = 26.0;
    w.base.y1 = 240.0 - 32.0;
    w.base.item_width = 120;
    let xo = (120 - 320) as f32 * 0.5;
    w.base.xo = xo;
    w.base.xoo = xo;
    w.base.last_xoo = xo;
    w
}

#[test]
fn golden_world_list_matches_cpp() {
    let json = read_golden("gui/world_list.json");
    let mut checks = 0usize;

    // 缓动
    let gq = case_lines(&json, "qio");
    let qs = [
        (0.0f32, 1.0, 0.0, 100.0),
        (0.25, 1.0, 0.0, 100.0),
        (0.75, 1.0, 0.0, 100.0),
        (2.0, 4.0, -100.0, 20.0),
    ];
    for (i, (t, d, s, e)) in qs.iter().enumerate() {
        assert_eq!(
            sfield(gq[i], "args"),
            bits(quadratic_in_out(*t, *d, *s, *e)),
            "qio {i}"
        );
        checks += 1;
    }

    // tweenInited 反推
    let gt = case_lines(&json, "tween_init");
    let mut w = make();
    w.td = mc_client::world_list::TweenData {
        cur: 0.0,
        dur: 4.0,
        start: -100.0,
        stop: 20.0,
    };
    w.tween_inited();
    assert_eq!(
        sfield(gt[0], "args"),
        bits(w.base.x_inertia),
        "tween_init 0"
    );
    w.td.cur = 1.0;
    w.tween_inited();
    assert_eq!(
        sfield(gt[1], "args"),
        bits(w.base.x_inertia),
        "tween_init 1"
    );
    checks += 2;

    // 吸附
    let gs = case_lines(&json, "snap");
    let mut w = make();
    w.base.x_inertia = 0.5;
    w.base.drag_state = -1;
    let upd = w.tick();
    let got = format!(
        "{}:{}:{}:{}:{}:{}:{}",
        bits(w.base.x_inertia),
        bits(w.td.start),
        bits(w.td.stop),
        bits(w.td.cur),
        bits(w.td.dur),
        w.mode,
        upd as i32
    );
    assert_eq!(sfield(gs[0], "args"), got, "snap");
    checks += 1;

    let gd = case_lines(&json, "snap_done");
    let mut guard = 0;
    while w.mode == 1 && guard < 20 {
        w.tick();
        guard += 1;
    }
    let got = format!(
        "{}:{}:{}:{}:{}:{}",
        w.mode,
        bits(w.base.xo),
        bits(w.base.xoo),
        w.selected_item,
        w.current_tick,
        bits(w.base.x_inertia)
    );
    assert_eq!(sfield(gd[0], "args"), got, "snap_done");
    checks += 1;

    // 高速/中速衰减
    let gf = case_lines(&json, "fast");
    for (i, v) in [8.0f32, 4.5, 2.0].iter().enumerate() {
        let mut w = make();
        w.base.x_inertia = *v;
        w.base.drag_state = -1;
        w.tick();
        assert_eq!(
            sfield(gf[i], "args"),
            format!("{}:{}", bits(w.base.x_inertia), w.mode),
            "fast {i}"
        );
        checks += 1;
    }

    // 吸附预测与时长
    let gs2 = case_lines(&json, "snap2");
    for (i, (xo, inertia)) in [(18.0f32, 0.9f32), (79.0, 0.05)].iter().enumerate() {
        let mut w = make();
        w.base.xo = *xo;
        w.base.xoo = *xo;
        w.base.x_inertia = *inertia;
        w.base.drag_state = -1;
        w.tick();
        let got = format!(
            "{}:{}:{}:{}",
            bits(w.td.start),
            bits(w.td.stop),
            bits(w.td.dur),
            w.mode
        );
        assert_eq!(sfield(gs2[i], "args"), got, "snap2 {i}");
        checks += 1;
    }

    // cap 清 mode
    let gc = case_lines(&json, "cap_mode");
    let mut w = make();
    w.mode = 1;
    w.base.xo = 999.0;
    let capped = w.cap_x_position();
    assert_eq!(
        sfield(gc[0], "args"),
        format!("{}:{}:{}", capped as i32, w.mode, bits(w.base.xo)),
        "cap_mode"
    );
    checks += 1;

    // step
    let gl = case_lines(&json, "step_left");
    let mut w = make();
    for (i, sel) in [-1, 0, 2].iter().enumerate() {
        w.selected_item = *sel;
        let ok = w.step(-1);
        let got = format!(
            "{}:{}:{}:{}",
            sel,
            ok as i32,
            bits(w.td.stop),
            bits(w.base.x_inertia)
        );
        assert_eq!(sfield(gl[i], "args"), got, "step_left {i}");
        checks += 1;
    }
    let gr = case_lines(&json, "step_right");
    let mut w = make();
    for (i, sel) in [-1, 0, 2].iter().enumerate() {
        w.selected_item = *sel;
        let ok = w.step(1);
        let got = format!(
            "{}:{}:{}:{}",
            sel,
            ok as i32,
            bits(w.td.stop),
            bits(w.base.x_inertia)
        );
        assert_eq!(sfield(gr[i], "args"), got, "step_right {i}");
        checks += 1;
    }

    // commit
    let gcm = case_lines(&json, "commit");
    let mut w = make();
    let entries = vec![
        (
            "World A".to_string(),
            "2026-01-01".to_string(),
            "worlda".to_string(),
            "Creative".to_string(),
        ),
        (
            "World B".to_string(),
            "2026-02-02".to_string(),
            "worldb".to_string(),
            "Survival".to_string(),
        ),
    ];
    let built = w.commit(&entries);
    let s = built
        .iter()
        .map(|e| {
            format!(
                "{}:{}:{}:{}:{}",
                e.name, e.date, e.id, e.game_type, e.image_name
            )
        })
        .collect::<Vec<_>>()
        .join("|");
    assert_eq!(
        sfield(gcm[0], "args"),
        format!("{s}:sel={}", w.selected_item)
    );
    checks += 1;

    assert!(checks >= 15, "检查点过少: {checks}");
}
