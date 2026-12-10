//! 物品栏面板对拍（PORT-CLIENT-029，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_inventory_cases()）。

use mc_client::inventory_pane::{
    count_text_pos, draw_scroll_bar, marker_quads, on_select, slot_color, GuiScale,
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
fn golden_inventory_matches_cpp() {
    let json = read_golden("gui/inventory.json");
    let mut checks = 0usize;

    // 槽位颜色
    let gs = case_lines(&json, "slot_color");
    let combos = [
        (false, 0, false, 5),
        (true, 0, false, 5),
        (true, 0, false, 0),
        (true, 3, true, 5),
        (true, 7, true, 0),
    ];
    for (i, (allowed, ticks, is_last, count)) in combos.iter().enumerate() {
        let (r, g, b, a) = slot_color(*allowed, *ticks, *is_last, *count);
        assert_eq!(
            sfield(gs[i], "args"),
            format!("{r},{g},{b},{a}"),
            "slot_color {i}"
        );
        checks += 1;
    }

    // 标记条
    let mut t = Tesselator::new();
    let v = marker_quads(&mut t, 40.0, 60.0, 0.5, 1);
    check_verts(&json, "marker", &v, &mut checks);
    let mut t = Tesselator::new();
    let v = marker_quads(&mut t, 40.0, 60.0, 0.5, 2);
    check_verts(&json, "marker_type2", &v, &mut checks);

    // 滚动条
    let gsb = case_lines(&json, "scrollbar");
    let mut t = Tesselator::new();
    let v = draw_scroll_bar(&mut t, 10, 200, 0.0, 30.0, 7.0 / 3.0, 20.0, 0.0);
    assert!(v.is_empty());
    assert_eq!(sfield(gsb[0], "args"), "none");
    checks += 1;
    let mut t = Tesselator::new();
    let v = draw_scroll_bar(&mut t, 10, 200, 0.0, 30.0, 7.0 / 3.0, 20.0, 0.5);
    check_verts(&json, "scrollbar_1", &v, &mut checks);
    checks += 1;

    // onSelect 与闪烁计时
    let gos = case_lines(&json, "on_select");
    let gtk = case_lines(&json, "tick");
    let mut idx = -1;
    let mut ticks = 0;
    for (i, (allowed, add_ok)) in [(true, true), (false, true), (true, false)]
        .iter()
        .enumerate()
    {
        let ret = on_select(&mut idx, &mut ticks, *allowed, *add_ok, 3);
        assert_eq!(
            sfield(gos[i], "args"),
            format!("{}:{}:{}", ret as i32, idx, ticks),
            "on_select {i}"
        );
        ticks -= 1;
        assert_eq!(sfield(gtk[i], "args"), ticks.to_string(), "tick {i}");
        checks += 2;
    }

    // 计数文本位置
    let gcp = case_lines(&json, "count_pos");
    let g = GuiScale::default();
    for (i, xf) in [100.0f32, 103.0].iter().enumerate() {
        let (tx, ty) = count_text_pos(&g, *xf, 60.0, 4);
        assert_eq!(
            sfield(gcp[i], "args"),
            format!("{}:{}", bits(tx), bits(ty)),
            "count_pos {i}"
        );
        checks += 1;
    }

    assert!(checks >= 18, "检查点过少: {checks}");
}
