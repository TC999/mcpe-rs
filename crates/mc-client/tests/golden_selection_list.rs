//! 可滚动选择列表对拍（PORT-CLIENT-016，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_selection_list_cases()）。

use mc_client::selection_list::SelectionList;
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

fn make(num: i32, header: i32) -> SelectionList {
    let mut s = SelectionList::new(320, 240, 32, 208, 24, num);
    s.set_render_header(header > 0, header);
    s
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
fn golden_selection_list_matches_cpp() {
    let json = read_golden("gui/selection_list.json");
    let mut checks = 0usize;

    // 上限
    let gm = case_lines(&json, "max_position");
    for (i, (num, item, header)) in [(8, 24, 0), (8, 24, 32), (3, 20, 0)].iter().enumerate() {
        let mut s = make(*num, *header);
        s.item_height = *item;
        assert_eq!(
            sfield(gm[i], "args"),
            s.get_max_position().to_string(),
            "max_position {i}"
        );
        checks += 1;
    }

    // 命中
    let gi = case_lines(&json, "item_at");
    let mut s = make(8, 0);
    for (i, (x, y, yo)) in [
        (160, 33, 0),
        (160, 56, 0),
        (160, 57, 0),
        (1, 40, 0),
        (160, 40, 20),
        (160, 80, 20),
        (270, 40, 0),
    ]
    .iter()
    .enumerate()
    {
        s.yo = *yo as f32;
        assert_eq!(
            sfield(gi[i], "args"),
            s.get_item_at_position(*x, *y).to_string(),
            "item_at {i}"
        );
        checks += 1;
    }

    // cap
    let gc = case_lines(&json, "cap");
    for (i, v) in [-10.0f32, 0.0, 50.0, 160.0, 1000.0].iter().enumerate() {
        let mut s = make(8, 0);
        s.yo = *v;
        s.cap_y_position();
        assert_eq!(sfield(gc[i], "args"), bits(s.yo), "cap {i}");
        checks += 1;
    }

    // cap：负上限与 (-1,0) 区间
    {
        let mut s = make(1, 0);
        s.yo = 0.0;
        s.cap_y_position();
        assert_eq!(sfield(gc[5], "args"), bits(s.yo), "cap 5");
        let mut s = make(8, 0);
        s.yo = -0.5;
        s.cap_y_position();
        assert_eq!(sfield(gc[6], "args"), bits(s.yo), "cap 6");
        checks += 2;
    }

    // 鼠标序列
    let gmu = case_lines(&json, "mouse");
    let mut s = make(8, 0);
    let events = [
        (true, 40, 1000i64),
        (true, 44, 1010),
        (true, 60, 1020),
        (true, 90, 1030),
        (false, 90, 1040),
        (true, 80, 2000),
        (true, 82, 2010),
        (false, 82, 2100),
        (true, 120, 3000),
        (true, 121, 3010),
        (true, 141, 3020),
        (false, 141, 3100),
        (true, 160, 4000),
        (false, 160, 4500),
        (true, 200, 5000),
        (true, 201, 5010),
        (false, 201, 5350),
    ];
    for (i, (down, ym, ms)) in events.iter().enumerate() {
        let sel = s.handle_mouse(*down, *ym, *ms).unwrap_or(-1);
        let got = format!(
            "{}:{}:{}:{}:{}:{}:{}",
            sel,
            s.drag_state,
            bits(s.yo),
            bits(s.y_inertia),
            bits(s.y_drag),
            s.selection_y,
            s.last_selection_time
        );
        assert_eq!(sfield(gmu[i], "args"), got, "mouse {i}");
        checks += 1;
    }

    // 可见行
    let gv = case_lines(&json, "visible");
    let mut s = make(8, 0);
    s.yo = 10.0;
    let joined = s
        .visible_rows()
        .iter()
        .map(|(i, y, h)| format!("{i}:{}:{}", bits(*y), bits(*h)))
        .collect::<Vec<_>>()
        .join("|");
    assert_eq!(sfield(gv[0], "args"), joined, "visible");
    checks += 1;

    // yo=40：首行部分在上方被裁掉
    let mut s2 = make(8, 0);
    s2.yo = 40.0;
    let j2 = s2
        .visible_rows()
        .iter()
        .map(|(i, y, h)| format!("{i}:{}:{}", bits(*y), bits(*h)))
        .collect::<Vec<_>>()
        .join("|");
    assert_eq!(sfield(gv[1], "args"), j2, "visible 1");
    checks += 1;

    // 选中行 / 渐隐
    let mut t = Tesselator::new();
    let v = s.selected_row_quad(40.0, 20.0, &mut t);
    check_verts(&json, "selected_row", &v, &mut checks);
    let mut t = Tesselator::new();
    let v = s.fade_quads(&mut t);
    check_verts(&json, "fade", &v, &mut checks);

    assert!(checks >= 25, "检查点过少: {checks}");
}

#[test]
fn header_shifts_rows() {
    let mut a = make(4, 0);
    let b = {
        let mut s = make(4, 32);
        s.set_render_header(true, 32);
        s
    };
    a.yo = 0.0;
    let ra = a.visible_rows();
    let rb = b.visible_rows();
    assert_eq!(ra.len(), rb.len());
    assert_eq!(rb[0].1 - ra[0].1, 32.0);
}
