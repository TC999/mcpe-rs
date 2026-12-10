//! 分块剔除与实体渲染过滤对拍（PORT-CLIENT-039，L0）。
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_level_cull_cases()）。

use mc_client::level_cull::{
    cull_chunks, has_chunk_at, render_sort, select_render_entities, EntityView,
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
fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

fn ents() -> Vec<EntityView> {
    // 与生成器相同：相机 (10,10,10)，viewScale 1
    let mk = |x: f32, rid: i32, is_player: bool, sleeping: bool| EntityView {
        x,
        y: 10.0,
        z: 10.0,
        x_old: 0.0,
        y_old: 0.0,
        z_old: 0.0,
        bb: (0.0, 0.0, 0.0, 2.0, 2.0, 2.0),
        view_scale: 1.0,
        renderer_id: rid,
        is_player,
        sleeping,
    };
    vec![
        mk(12.0, 3, false, false),
        mk(40.0, 1, false, false),
        mk(10.0, 2, true, false), // 相机玩家，非第三人称 → 跳过
        EntityView {
            x: 0.0,
            y: 127.0,
            z: 0.0,
            x_old: 0.0,
            y_old: 0.0,
            z_old: 0.0,
            bb: (0.0, 0.0, 0.0, 1.0, 1.0, 1.0),
            view_scale: 1.0,
            renderer_id: 0,
            is_player: false,
            sleeping: false,
        },
        mk(12.0, 5, true, true), // 玩家但睡觉 → 保留
    ]
}

const MAP3: [bool; 9] = [true, false, false, false, false, false, false, false, false];

#[test]
fn golden_level_cull_matches_cpp() {
    let json = read_golden("client/level_cull.json");
    let mut checks = 0usize;

    // 分块剔除
    let gc = case_lines(&json, "cull");
    let empty: Vec<bool> = (0..20).map(|i| i == 0 || i == 3 || i == 17).collect();
    let visible: Vec<bool> = (0..20).map(|i| i % 5 != 0).collect();
    for (i, step) in [0i32, 1, 7].iter().enumerate() {
        let culled = cull_chunks(&empty, &visible, *step);
        assert_eq!(sfield(gc[i], "args"), culled.to_string(), "cull {i}");
        checks += 1;
    }

    // hasChunkAt
    let gh = case_lines(&json, "has_chunk");
    let hc: [(i32, i32, i32); 5] = [(1, 1, 1), (0, -1, 0), (0, 128, 0), (15, 5, 15), (16, 5, 0)];
    for (i, (x, y, z)) in hc.iter().enumerate() {
        let ok = has_chunk_at(*x, *y, *z, &MAP3, 3);
        assert_eq!(
            sfield(gh[i], "args"),
            (ok as i32).to_string(),
            "has_chunk {i}"
        );
        checks += 1;
    }

    // 渲染过滤与排序（第一人称）
    let gr = case_lines(&json, "render_select");
    let es = ents();
    let vis: Vec<bool> = vec![true; 5];
    let mut sel = select_render_entities(&es, 10.0, 10.0, 10.0, &vis, false, Some(2), &MAP3, 3);
    render_sort(&es, &mut sel);
    let got = if sel.is_empty() {
        "none".to_string()
    } else {
        sel.iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    assert_eq!(sfield(gr[0], "args"), got, "render_select");
    checks += 1;

    // 第三人称：玩家不跳过
    let gt = case_lines(&json, "render_third");
    let mut sel = select_render_entities(&es, 10.0, 10.0, 10.0, &vis, true, Some(2), &MAP3, 3);
    render_sort(&es, &mut sel);
    let got = if sel.is_empty() {
        "none".to_string()
    } else {
        sel.iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    assert_eq!(sfield(gt[0], "args"), got, "render_third");
    checks += 1;

    // 不可见实体被剔除
    let gv = case_lines(&json, "render_vis");
    let vis2: Vec<bool> = vec![true, false, true, true, true];
    let mut sel = select_render_entities(&es, 10.0, 10.0, 10.0, &vis2, false, Some(2), &MAP3, 3);
    render_sort(&es, &mut sel);
    let got = if sel.is_empty() {
        "none".to_string()
    } else {
        sel.iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    assert_eq!(sfield(gv[0], "args"), got, "render_vis");
    checks += 1;

    assert!(checks >= 10, "检查点过少: {checks}");
}
