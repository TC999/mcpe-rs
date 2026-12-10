//! 横向滚动列表对拍（PORT-CLIENT-024，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_rolled_list_cases()）。

use mc_client::rolled_list::RolledListH;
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

fn make() -> RolledListH {
    RolledListH::new(320, 240, 0, 320, 0, 208, 120, 3)
}

#[test]
fn golden_rolled_list_matches_cpp() {
    let json = read_golden("gui/rolled_list.json");
    let mut checks = 0usize;

    // 构造
    let r = make();
    let got = format!(
        "{}:{}:{}:{}",
        bits(r.xo),
        bits(r.xoo),
        bits(r.last_xoo),
        r.drag_state
    );
    assert_eq!(sfield(case_lines(&json, "ctor")[0], "args"), got, "ctor");
    checks += 1;

    // 上限
    let gm = case_lines(&json, "maxpos");
    let combos = [(3, 120, 0), (3, 120, 40), (5, 80, 0)];
    for (i, (n, iw, hw)) in combos.iter().enumerate() {
        let mut r = make();
        r.num_items = *n;
        r.item_width = *iw;
        r.set_render_header(*hw > 0, *hw);
        assert_eq!(
            sfield(gm[i], "args"),
            r.get_max_position().to_string(),
            "maxpos {i}"
        );
        checks += 1;
    }

    // 命中
    let gi = case_lines(&json, "item_at");
    let pts = [
        (200, 100, -100.0f32),
        (100, 100, -100.0),
        (320, 100, -100.0),
        (200, 220, -100.0),
        (200, 100, 0.0),
        (150, 20, 40.0),
        (200, 0, -100.0),
    ];
    let mut r = make();
    for (i, (x, y, xo)) in pts.iter().enumerate() {
        r.xo = *xo;
        assert_eq!(
            sfield(gi[i], "args"),
            r.get_item_at_position(*x, *y).to_string(),
            "item_at {i}"
        );
        checks += 1;
    }

    // capXPosition
    let gc = case_lines(&json, "cap");
    let mut r = make();
    for (i, v) in [-200.0f32, 0.0, 300.0].iter().enumerate() {
        r.xo = *v;
        r.x_inertia = 5.0;
        let clamped = r.cap_x_position();
        let got = format!("{}:{}:{}", bits(r.xo), bits(r.x_inertia), clamped as i32);
        assert_eq!(sfield(gc[i], "args"), got, "cap {i}");
        checks += 1;
    }

    // tick 与 getPos
    let gt = case_lines(&json, "tick");
    let gp = case_lines(&json, "pos");
    let mut r = make();
    r.xo = -60.0;
    r.tick();
    assert_eq!(
        sfield(gt[0], "args"),
        format!("{}:{}:{}", bits(r.xoo), bits(r.xinertia), bits(r.last_xoo)),
        "tick 0"
    );
    r.xo = -20.0;
    r.tick();
    assert_eq!(
        sfield(gt[1], "args"),
        format!("{}:{}:{}", bits(r.xoo), bits(r.xinertia), bits(r.last_xoo)),
        "tick 1"
    );
    for (i, a) in [0.0f32, 0.5, 1.0].iter().enumerate() {
        assert_eq!(sfield(gp[i], "args"), bits(r.get_pos(*a)), "pos {i}");
        checks += 1;
    }
    checks += 2;

    // 鼠标脚本体
    let gmu = case_lines(&json, "mouse");
    let mut r = make();
    enum Ev {
        Tick,
        Mouse(i32, i32, bool, i64),
    }
    use Ev::*;
    let events = [
        Tick,
        Mouse(200, 100, true, 1000),
        Tick,
        Mouse(200, 100, true, 1010),
        Mouse(200, 100, false, 1020),
        Tick,
        Mouse(200, 100, true, 1030),
        Mouse(200, 100, false, 1040),
        Tick,
        Mouse(250, 100, true, 1050),
        Mouse(150, 100, true, 1060),
        Mouse(150, 100, false, 1070),
        Tick,
    ];
    for (i, ev) in events.iter().enumerate() {
        let (tag, sel) = match ev {
            Tick => {
                r.tick();
                ("tick", -1)
            }
            Mouse(xm, ym, down, now) => {
                let (sel, _) = r.handle_mouse(*xm, *ym, *down, *now, 0.5);
                (if *down { "down" } else { "up" }, sel.unwrap_or(-1))
            }
        };
        let got = format!(
            "{}:{}:{}:{}:{}:{}:{}:{}:{}",
            tag,
            r.drag_state,
            bits(r.xo),
            bits(r.xoo),
            bits(r.x_inertia),
            bits(r.xinertia),
            bits(r.last_xoo),
            sel,
            r.last_selection
        );
        assert_eq!(sfield(gmu[i], "args"), got, "mouse {i}");
        checks += 1;
    }

    // 惯性夹紧与微小惯性清零
    let gin = case_lines(&json, "inertia");
    for (i, v) in [15.0f32, 1.5, -15.0].iter().enumerate() {
        let mut r = make();
        r.drag_state = 0;
        r.xinertia = *v;
        r.x_inertia = 0.0;
        r.xoo = 0.0;
        r.last_selection_time = 1000;
        r.last_selection = 0;
        r.selection_x = 200;
        let (sel, _) = r.handle_mouse(200, 100, false, 1010, 0.5);
        let got = format!("{}:{}:{}", bits(r.x_inertia), bits(r.xo), sel.unwrap_or(-1));
        assert_eq!(sfield(gin[i], "args"), got, "inertia {i}");
        checks += 1;
    }

    // 释放点偏移 12 像素 → 不选中
    let gto = case_lines(&json, "tap_offset");
    let mut r = make();
    let _ = r.handle_mouse(200, 100, false, 1900, 0.5);
    let _ = r.handle_mouse(200, 100, true, 2000, 0.5);
    let (sel, _) = r.handle_mouse(212, 100, false, 2010, 0.5);
    assert_eq!(
        sfield(gto[0], "args"),
        format!("{}:{}", sel.unwrap_or(-1), bits(r.xo)),
        "tap_offset"
    );
    checks += 1;

    assert!(checks >= 25, "检查点过少: {checks}");
}
