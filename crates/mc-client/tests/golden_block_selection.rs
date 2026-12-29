//! 创造模式方块选择屏对拍（PORT-CLIENT-122，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_block_selection_cases()），
//! 覆盖 IngameBlockSelectionScreen.cpp:33-219 的布局、命中、允许范围与底板几何。

use mc_client::block_selection::{render_slots_geometry, BlockSelectionLayout};
use mc_render::tesselator::Vertex;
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

fn layout(creative: bool) -> BlockSelectionLayout {
    BlockSelectionLayout::new(creative, 45, 480, 320)
}

#[test]
fn golden_block_selection_layout_matches_cpp() {
    let json = read_golden("client/block_selection.json");
    let mut checks = 0usize;

    for (k, creative) in [true, false].iter().enumerate() {
        let l = layout(*creative);
        let got = format!(
            "{}:{}:{}:{}:{}",
            l.cols,
            l.rows,
            l.size,
            l.slot_height(),
            l.slot_pos_x(0)
        );
        let g = case_lines(&json, "layout");
        assert_eq!(
            sfield(g[k], "args"),
            got,
            "layout {k} (creative={creative})"
        );
        checks += 1;

        let got = format!(
            "{}:{}:{}",
            l.slot_pos_y(0),
            l.slot_pos_y(1),
            l.slot_pos_y(l.rows - 1)
        );
        let g = case_lines(&json, "slot_y");
        assert_eq!(sfield(g[k], "args"), got, "slot_y {k}");
        checks += 1;
    }

    // 命中换算（9 列）
    let l = layout(false);
    let left = l.width / 2 - l.cols * 10;
    let top = -4 + l.slot_pos_y(0);
    let pts = [
        (left, top),
        (left + 20, top),
        (left, top + 22),
        (left - 1, top),
        (left + 9 * 20, top),
        (left + 40, top),
    ];
    for (i, (x, y)) in pts.iter().enumerate() {
        let g = case_lines(&json, "hit");
        assert_eq!(
            sfield(g[i], "args"),
            l.selected_slot_at(*x, *y).to_string(),
            "hit {i} ({x},{y})"
        );
        checks += 1;
    }

    for (i, slot) in [0, 35, 36, -1].iter().enumerate() {
        let g = case_lines(&json, "allowed");
        let got = if l.is_allowed(*slot) { "1" } else { "0" };
        assert_eq!(sfield(g[i], "args"), got, "allowed {i} (slot={slot})");
        checks += 1;
    }

    assert!(checks >= 14, "检查点过少: {checks}");
}

#[test]
fn golden_block_selection_geometry_matches_cpp() {
    let json = read_golden("client/block_selection.json");
    let mut checks = 0usize;

    // 9 列首行：1 块 182x22
    let mut l = layout(false);
    l.selected_item = -1; // 只画底板
    let verts = render_slots_geometry(&l);
    // 4 行 × 1 块 = 4 quad = 24 顶点；取首块（6 顶点）与 golden 的 row_9 比对
    let g = case_lines(&json, "row_9");
    assert_eq!(g.len(), 6, "row_9 应为 1 个 quad");
    for (i, v) in verts.iter().take(6).enumerate() {
        assert_eq!(sfield(g[i], "args"), vbits(v), "row_9 #{i}");
        checks += 1;
    }

    // 13 列首行：2 块（162 + 100）
    let mut l13 = layout(true);
    l13.selected_item = -1;
    let verts13 = render_slots_geometry(&l13);
    let g = case_lines(&json, "row_13");
    assert_eq!(g.len(), 12, "row_13 应为 2 个 quad");
    for (i, v) in verts13.iter().take(12).enumerate() {
        assert_eq!(sfield(g[i], "args"), vbits(v), "row_13 #{i}");
        checks += 1;
    }

    assert!(checks >= 18, "检查点过少: {checks}");
}
