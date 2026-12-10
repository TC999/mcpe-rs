//! 滚动网格面板对拍（PORT-CLIENT-028，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_scrolling_pane_cases()）。

use mc_client::scrolling_pane::{
    GridItem, IntRect, ScrollBar, ScrollingPane, SF_LOCK_X, SF_MULTI_SELECT, SF_SHOW_SCROLLBAR,
    SF_WRAP_X,
};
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

fn pane(flags: i32, cols: i32, n: i32, item: i32) -> ScrollingPane {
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
            w: item,
            h: item,
        },
        cols,
        n,
        IntRect::default(),
    )
}

#[test]
fn golden_scrolling_pane_matches_cpp() {
    let json = read_golden("gui/scrolling_pane.json");
    let mut checks = 0usize;

    // 构造
    let gc = case_lines(&json, "ctor");
    let combos = [
        (SF_SHOW_SCROLLBAR, 0, 30, 24),
        (SF_SHOW_SCROLLBAR, 4, 10, 24),
        (-1, 0, 3, 50),
        (0, 0, 3, 300),
    ];
    for (i, (flags, cols, n, item)) in combos.iter().enumerate() {
        let p = pane(*flags, *cols, *n, *item);
        let got = format!(
            "{}:{}|v={},{},{},{}|h={},{},{},{}|sel={}",
            p.columns,
            p.rows,
            bits(p.v_scroll.x),
            bits(p.v_scroll.y),
            bits(p.v_scroll.w),
            bits(p.v_scroll.h),
            bits(p.h_scroll.x),
            bits(p.h_scroll.y),
            bits(p.h_scroll.w),
            bits(p.h_scroll.h),
            p.selected.len()
        );
        assert_eq!(sfield(gc[i], "args"), got, "ctor {i}");
        checks += 1;
    }

    // getItemForPos
    let gi = case_lines(&json, "item_for_pos");
    let mut p = pane(SF_LOCK_X | SF_WRAP_X, 0, 30, 24);
    for (i, (x, y, screen, fpx, fpy)) in [
        (34.0f32, 44.0, true, 0.0f32, 0.0f32),
        (24.0, 0.0, false, 24.0, 0.0),
        (-10.0, 0.0, false, 0.0, 0.0),
        (0.0, 0.0, false, -48.0, 0.0),
    ]
    .iter()
    .enumerate()
    {
        p.fpx = *fpx;
        p.fpy = *fpy;
        let g = p.get_item_for_pos(*x, *y, *screen);
        let got = format!("{}:{},{}:{},{}", g.id, g.x, g.y, bits(g.xf), bits(g.yf));
        assert_eq!(sfield(gi[i], "args"), got, "item_for_pos {i}");
        checks += 1;
    }

    // 网格条目可视性
    let gg = case_lines(&json, "grid_item");
    let bbox2 = IntRect {
        x: 10,
        y: 20,
        w: 192,
        h: 120,
    };
    let p = ScrollingPane::new(
        SF_LOCK_X,
        bbox2,
        IntRect {
            x: 0,
            y: 0,
            w: 24,
            h: 24,
        },
        0,
        30,
        IntRect::default(),
    );
    for (i, idx) in [0, 8, 9, 29, 7].iter().enumerate() {
        let (g, vis): (GridItem, bool) = p.get_grid_item_for_slow(*idx);
        let got = format!(
            "{}:{}:{},{}:{},{}",
            vis as i32,
            g.id,
            g.x,
            g.y,
            bits(g.xf),
            bits(g.yf)
        );
        assert_eq!(sfield(gg[i], "args"), got, "grid_item {i}");
        checks += 1;
    }

    // 内容尺寸与滚动条
    let gcs = case_lines(&json, "content_size");
    let mut p = pane(SF_SHOW_SCROLLBAR, 0, 30, 24);
    p.adjust_content_size();
    assert_eq!(
        sfield(gcs[0], "args"),
        format!(
            "{}x{}",
            p.adjusted_content_size.w, p.adjusted_content_size.h
        )
    );
    checks += 1;

    let gind = case_lines(&json, "indicators");
    for (i, off) in [0.0f32, 40.0, -40.0].iter().enumerate() {
        p.content_offset = (*off, *off);
        p.update_horizontal_scroll_indicator();
        p.update_vertical_scroll_indicator();
        let got = format!(
            "h={},{}:v={},{}",
            bits(p.h_scroll.x),
            bits(p.h_scroll.w),
            bits(p.v_scroll.y),
            bits(p.v_scroll.h)
        );
        assert_eq!(sfield(gind[i], "args"), got, "indicators {i}");
        checks += 1;
    }

    // 大内容触发最小指示器长度
    let gbig = case_lines(&json, "indicator_big");
    let mut big = pane(SF_SHOW_SCROLLBAR, 0, 3000, 24);
    big.adjust_content_size();
    big.content_offset = (0.0, -1000.0);
    big.update_vertical_scroll_indicator();
    assert_eq!(
        sfield(gbig[0], "args"),
        format!("{}:{}", bits(big.v_scroll.y), bits(big.v_scroll.h)),
        "indicator_big"
    );
    checks += 1;

    // 渐隐
    let gfi = case_lines(&json, "fade_in");
    let mut sb = ScrollBar {
        alpha: 0.0,
        fading: 1,
        ..ScrollBar::default()
    };
    for (i, line) in gfi.iter().enumerate() {
        ScrollingPane::update_scroll_fade(&mut sb);
        assert_eq!(
            sfield(line, "args"),
            format!("{}:{}", bits(sb.alpha), sb.fading),
            "fade_in {i}"
        );
        checks += 1;
    }
    let gfo = case_lines(&json, "fade_out");
    sb.alpha = 1.0;
    sb.fading = 0;
    for (i, line) in gfo.iter().enumerate() {
        ScrollingPane::update_scroll_fade(&mut sb);
        assert_eq!(
            sfield(line, "args"),
            format!("{}:{}", bits(sb.alpha), sb.fading),
            "fade_out {i}"
        );
        checks += 1;
    }

    // 选中语义
    let gss = case_lines(&json, "select_single");
    let mut p = pane(0, 0, 5, 24);
    assert_eq!(sfield(gss[0], "args"), p.selected_id.to_string());
    p.set_selected(3, true);
    assert_eq!(p.selected_id, 3);
    p.set_selected(2, true);
    assert_eq!(sfield(gss[1], "args"), "2");
    checks += 2;

    let gsm = case_lines(&json, "select_multi");
    let mut m = pane(SF_MULTI_SELECT, 0, 5, 24);
    m.set_selected(1, true);
    m.set_selected(3, true);
    let got: String = m
        .selected
        .iter()
        .map(|v| if *v { '1' } else { '0' })
        .collect();
    assert_eq!(sfield(gsm[0], "args"), got);
    checks += 1;

    // onSelect 内部语义
    let gmi = case_lines(&json, "select_multi_internal");
    let mut m2 = pane(SF_MULTI_SELECT, 0, 5, 24);
    m2.on_select_internal(2, true);
    let got: String = m2
        .selected
        .iter()
        .map(|v| if *v { '1' } else { '0' })
        .collect();
    assert_eq!(sfield(gmi[0], "args"), got);
    checks += 1;

    let gcl = case_lines(&json, "select_clear");
    let mut s3 = pane(0, 0, 5, 24);
    s3.set_selected(3, true);
    s3.set_selected(3, false);
    assert_eq!(
        sfield(gcl[0], "args"),
        s3.selected_id.to_string(),
        "select_clear"
    );
    checks += 1;

    assert!(checks >= 20, "检查点过少: {checks}");
}
