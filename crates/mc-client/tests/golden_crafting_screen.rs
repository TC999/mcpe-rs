//! 合成屏对拍（PORT-CLIENT-037，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_crafting_screen_cases()）。

use mc_client::crafting_screen::{
    assign_categories, recheck_recipes, setup_positions, sort_text, CraftItem,
};
use mc_client::item_pack::ItemPack;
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

#[test]
fn golden_crafting_screen_matches_cpp() {
    let json = read_golden("gui/crafting_screen.json");
    let mut checks = 0usize;

    // 布局
    let gl = case_lines(&json, "layout");
    for (k, (w, h, n)) in [(320, 240, 4), (480, 320, 6), (320, 240, 3)]
        .iter()
        .enumerate()
    {
        let l = setup_positions(*w, *h, *n);
        let cats = l
            .category_buttons
            .iter()
            .map(|b| format!("{},{},{}x{}", b.x, b.y, b.w, b.h))
            .collect::<Vec<_>>()
            .join(";");
        let got = format!(
            "bh={}|{}|craft={},{},{}x{}|close={},{},{}x{}|pane={},{},{}x{}|frame={}x{}",
            l.button_height,
            cats,
            l.craft.x,
            l.craft.y,
            l.craft.w,
            l.craft.h,
            l.close.x,
            l.close.y,
            l.close.w,
            l.close.h,
            l.pane.x,
            l.pane.y,
            l.pane.w,
            l.pane.h,
            l.pane_frame_size.0,
            l.pane_frame_size.1
        );
        assert_eq!(sfield(gl[k], "args"), got, "layout {k}");
        checks += 1;
    }

    // 排序前缀
    let gs = case_lines(&json, "sort_text");
    for (i, (id, text)) in [(35, "White Wool"), (351, "Red Dye"), (280, "Stick")]
        .iter()
        .enumerate()
    {
        assert_eq!(sfield(gs[i], "args"), sort_text(*id, text), "sort_text {i}");
        checks += 1;
    }

    // 分类归属
    let gc = case_lines(&json, "categories");
    let masks = [1, 2, 5];
    for (i, cat) in [1, 3, -1, 0].iter().enumerate() {
        let idxs = assign_categories(*cat, &masks);
        let got = if idxs.is_empty() {
            "none".to_string()
        } else {
            idxs.iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        assert_eq!(sfield(gc[i], "args"), got, "categories {i}");
        checks += 1;
    }

    // recheckRecipes
    let gr = case_lines(&json, "recheck");
    let mut pack = ItemPack::default();
    pack.add(100 * 512, 5);
    for a in 0..4 {
        pack.add(35 * 512 + a, 1);
    }
    pack.add(200 * 512, 2);
    pack.add(300 * 512, 1);

    let cases = [
        (vec![(100, 0, 3)], 200, 0),
        (vec![(100, 0, 9)], 200, 0),
        (vec![(35, -1, 4)], 300, 0),
        (vec![(35, -1, 5)], 300, 0),
        (vec![(100, -1, 2)], 300, 0),
    ];
    for (i, (needs, result_id, result_aux)) in cases.iter().enumerate() {
        let item = CraftItem {
            result_id: *result_id,
            result_aux: *result_aux,
            recipe_items: needs.clone(),
        };
        let st = &recheck_recipes(&[item], &pack)[0];
        let mut s = format!("{}|", st.inventory_count);
        for (id, _aux, has, need) in &st.needed {
            s.push_str(&format!("{id}@{has}/{need},"));
        }
        s.push_str(&format!("|{}", st.can_craft as i32));
        assert_eq!(sfield(gr[i], "args"), s, "recheck {i}");
        checks += 1;
    }

    assert!(checks >= 12, "检查点过少: {checks}");
}
