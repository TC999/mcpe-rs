//! 物品图标对拍（PORT-CLIENT-011，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_item_icon_cases()）。

use mc_client::item_icon::{
    fill_rect, get_atlas_pos, render_gui_item_decorations, render_gui_item_quad,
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
fn golden_item_icon_matches_cpp() {
    let json = read_golden("gui/item_icon.json");
    let mut checks = 0usize;

    // atlas 映射
    let atlas = [
        (1, 0),
        (4, 0),
        (6, 0),
        (6, 1),
        (18, 2),
        (35, 0),
        (35, 3),
        (351, 1),
        (351, 5),
        (400, 0),
        (-1, 0),
        (35, 8),
    ];
    let ga = case_lines(&json, "atlas");
    for (i, (id, aux)) in atlas.iter().enumerate() {
        assert_eq!(
            sfield(ga[i], "args"),
            get_atlas_pos(*id, *aux).to_string(),
            "atlas {i}"
        );
        checks += 1;
    }

    // 图集四边形
    let quads = [
        (4, 0, 1, true),
        (4, 0, 0, true),
        (6, 2, 3, true),
        (35, 0, 1, true),
        (400, 0, 1, true),
        (4, 0, 1, false),
    ];
    let gq = case_lines(&json, "quad");
    for (i, (id, aux, count, exists)) in quads.iter().enumerate() {
        let mut t = Tesselator::new();
        let r = render_gui_item_quad(&mut t, *id, *aux, *count, *exists, 10.0, 20.0, 16.0, 16.0);
        match r {
            None => assert_eq!(sfield(gq[i], "args"), "none", "quad {i}"),
            Some(v) => {
                assert_eq!(sfield(gq[i], "args"), "ok", "quad {i}");
                check_verts(&json, &format!("quad_{i}"), &v, &mut checks);
            }
        }
        checks += 1;
    }

    // 伤害条装饰
    let decs = [
        (1, 0, 100),
        (1, 10, 100),
        (1, 50, 100),
        (0, 10, 100),
        (1, 100, 100),
    ];
    for (i, (count, damage, maxd)) in decs.iter().enumerate() {
        let mut t = Tesselator::new();
        let v = render_gui_item_decorations(&mut t, *count, *damage, *maxd, 10.0, 20.0);
        check_verts(&json, &format!("dec_{i}"), &v, &mut checks);
    }

    // fillRect 单独
    let mut t = Tesselator::new();
    let v = fill_rect(&mut t, 1.0, 2.0, 3.0, 4.0, 0x123456);
    assert_eq!(v.len(), 6);
    // color(0x123456) → RGB 解包后 ABGR = 0xff563412
    assert_eq!(v[0].color, 0xff56_3412);

    assert!(checks > 40, "检查点过少: {checks}");
}

#[test]
fn atlas_table_edges() {
    assert_eq!(get_atlas_pos(-1, 0), -1);
    assert_eq!(get_atlas_pos(1000, 0), -1);
    // id 6 是 aux 表（返回 _6[aux&15]）
    assert_eq!(get_atlas_pos(6, 0), 139);
    assert_eq!(get_atlas_pos(6, 1), 140);
    assert_eq!(get_atlas_pos(6, 3), -1);
}
