//! 选项 UI 对拍（PORT-CLIENT-020，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_options_ui_cases()）。

use mc_client::options_ui::{
    toggle_image_size, ItemChild, OptionsGroup, OptionsItem, Slider, SliderType,
};
use mc_render::tesselator::{Tesselator, Vertex};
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

#[test]
fn golden_options_ui_matches_cpp() {
    let json = read_golden("gui/options_ui.json");
    let mut checks = 0usize;

    // 组布局
    let mut g = OptionsGroup::new(20, 40, 200);
    g.items.push(OptionsItem::new(ItemChild {
        width: 27,
        height: 14,
        x: 0,
        y: 0,
    }));
    g.items.push(OptionsItem::new(ItemChild {
        width: 100,
        height: 20,
        x: 0,
        y: 0,
    }));
    g.items.push(OptionsItem::new(ItemChild {
        width: 27,
        height: 14,
        x: 0,
        y: 0,
    }));
    g.setup_positions();
    let s = g
        .items
        .iter()
        .map(|it| {
            format!(
                "{},{}:{}x{}:{},{}",
                it.x, it.y, it.width, it.height, it.children[0].x, it.children[0].y
            )
        })
        .collect::<Vec<_>>()
        .join("|");
    let got = format!("{}|h={}", s, g.height);
    assert_eq!(sfield(case_lines(&json, "group")[0], "args"), got, "group");
    checks += 1;

    // 开关尺寸与标签偏移
    let (w, h) = toggle_image_size();
    assert_eq!(
        sfield(case_lines(&json, "toggle_size")[0], "args"),
        format!("{w}x{h}")
    );
    let mut it = OptionsItem::new(ItemChild {
        width: 27,
        height: 14,
        x: 0,
        y: 0,
    });
    it.x = 30;
    it.y = 10;
    it.width = 195;
    it.setup_positions();
    assert_eq!(
        sfield(case_lines(&json, "item_label")[0], "args"),
        format!("{}:{}", it.height, it.label_y_offset())
    );
    checks += 2;

    // 进度滑条
    let s = Slider::new_progress(10, 20, 100, 20, 0.5, 0.0, 1.0);
    let mut t = Tesselator::new();
    let (bar, ticks, handle_x) = s.render(&mut t);
    assert!(ticks.is_empty());
    check_verts(&json, "slider_bar", &bar, &mut checks);
    let gp = case_lines(&json, "slider_progress");
    assert_eq!(
        sfield(gp[0], "args"),
        format!(
            "{}:{}:{}",
            bits(s.percentage),
            handle_x,
            bits(s.progress_value())
        )
    );
    checks += 1;

    let mut s2 = s.clone();
    s2.mouse_clicked(20, 25);
    let p = s2.drag_to(60).expect("拖拽中");
    assert_eq!(
        sfield(case_lines(&json, "slider_drag")[0], "args"),
        bits(p),
        "drag 0"
    );
    let p2 = s2.drag_to(300).expect("拖拽中");
    assert_eq!(
        sfield(case_lines(&json, "slider_drag")[1], "args"),
        bits(p2),
        "drag 1"
    );
    let p3 = s2.drag_to(150).expect("拖拽中");
    assert_eq!(
        sfield(case_lines(&json, "slider_drag")[2], "args"),
        bits(p3),
        "drag 2"
    );
    checks += 3;

    // 步进滑条
    let st = Slider::new_steps(10, 20, 100, 20, vec![0, 2, 4], 2);
    assert_eq!(st.slider_type, SliderType::Step);
    let gs = case_lines(&json, "slider_step_init");
    assert_eq!(
        sfield(gs[0], "args"),
        format!("{}:{}", st.cur_step, st.cur_step_value)
    );
    checks += 1;

    let mut t = Tesselator::new();
    let (_, ticks, _) = st.render(&mut t);
    check_verts(&json, "slider_ticks", &ticks, &mut checks);

    let gr = case_lines(&json, "slider_step_release");
    for (i, pct) in [0.6f32, 0.9, 0.1].iter().enumerate() {
        let mut s3 = st.clone();
        s3.percentage = *pct;
        let val = s3.mouse_released().expect("步进值");
        let got = format!("{}:{}:{}", s3.cur_step, val, bits(s3.percentage));
        assert_eq!(sfield(gr[i], "args"), got, "step_release {i}");
        checks += 1;
    }

    assert!(checks >= 20, "检查点过少: {checks}");
}
