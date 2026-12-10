//! 合成匹配对拍（PORT-CLIENT-036，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_crafting_cases()）。

use mc_client::crafting_match::{
    Grid, ItemStack, ShapedRecipe, ShapelessRecipe, SIZE_2X2, SIZE_3X3,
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

fn stack(id: i32, count: i32, aux: i32) -> ItemStack {
    ItemStack { id, count, aux }
}

fn empty_grid() -> Grid {
    [None; 9]
}

#[test]
fn golden_crafting_matches_cpp() {
    let json = read_golden("client/crafting.json");
    let mut checks = 0usize;

    let shaped = ShapedRecipe {
        width: 2,
        height: 2,
        recipe_items: vec![
            Some(stack(1, 1, -1)),
            Some(stack(2, 1, -1)),
            Some(stack(3, 1, -1)),
            Some(stack(4, 1, -1)),
        ],
        result: stack(10, 1, 0),
    };

    // 有序配方
    let gs = case_lines(&json, "shaped");
    let mut g = empty_grid();
    g[0] = Some(stack(1, 1, 7));
    g[1] = Some(stack(2, 1, 0));
    g[3] = Some(stack(3, 1, 0));
    g[4] = Some(stack(4, 1, 0));
    assert_eq!(
        sfield(gs[0], "args"),
        (shaped.matches(&g) as i32).to_string()
    );
    checks += 1;

    let mut flipped = g;
    flipped.swap(0, 1);
    flipped.swap(3, 4);
    assert_eq!(
        sfield(gs[1], "args"),
        (shaped.matches(&flipped) as i32).to_string()
    );
    checks += 1;

    let mut shifted = empty_grid();
    shifted[1] = Some(stack(1, 1, 0));
    shifted[2] = Some(stack(2, 1, 0));
    shifted[4] = Some(stack(3, 1, 0));
    shifted[5] = Some(stack(4, 1, 0));
    assert_eq!(
        sfield(gs[2], "args"),
        (shaped.matches(&shifted) as i32).to_string()
    );
    checks += 1;

    let mut bad = g;
    bad[0] = Some(stack(9, 1, 0));
    assert_eq!(
        sfield(gs[3], "args"),
        (shaped.matches(&bad) as i32).to_string()
    );
    checks += 1;

    let mut extra = g;
    extra[8] = Some(stack(5, 1, 0));
    assert_eq!(
        sfield(gs[4], "args"),
        (shaped.matches(&extra) as i32).to_string()
    );
    checks += 1;

    // aux 语义
    let ga = case_lines(&json, "aux");
    let mut one = ShapedRecipe {
        width: 1,
        height: 1,
        recipe_items: vec![Some(stack(1, 1, 3))],
        result: stack(10, 1, 0),
    };
    let mut g1 = empty_grid();
    g1[0] = Some(stack(1, 1, 3));
    assert_eq!(sfield(ga[0], "args"), (one.matches(&g1) as i32).to_string());
    checks += 1;
    g1[0] = Some(stack(1, 1, 4));
    assert_eq!(sfield(ga[1], "args"), (one.matches(&g1) as i32).to_string());
    checks += 1;
    one.recipe_items = vec![Some(stack(1, 1, -1))];
    assert_eq!(sfield(ga[2], "args"), (one.matches(&g1) as i32).to_string());
    checks += 1;

    // 无序配方
    let gu = case_lines(&json, "shapeless");
    let sl = ShapelessRecipe {
        ingredients: vec![Some(stack(1, 1, -1)), Some(stack(2, 1, -1))],
        result: stack(11, 1, 0),
    };
    let mut g2 = empty_grid();
    g2[0] = Some(stack(1, 1, 0));
    g2[4] = Some(stack(2, 1, 0));
    assert_eq!(sfield(gu[0], "args"), (sl.matches(&g2) as i32).to_string());
    checks += 1;

    let mut g3 = g2;
    g3[8] = Some(stack(3, 1, 0));
    assert_eq!(sfield(gu[1], "args"), (sl.matches(&g3) as i32).to_string());
    checks += 1;

    let mut g4 = empty_grid();
    g4[0] = Some(stack(1, 1, 0));
    assert_eq!(sfield(gu[2], "args"), (sl.matches(&g4) as i32).to_string());
    checks += 1;

    let mut g5 = g2;
    g5[0] = Some(stack(1, 2, 0));
    assert_eq!(sfield(gu[3], "args"), (sl.matches(&g5) as i32).to_string());
    checks += 1;

    let sl2 = ShapelessRecipe {
        ingredients: vec![Some(stack(1, 1, -1)), Some(stack(1, 1, -1))],
        result: stack(12, 1, 0),
    };
    let mut g6 = empty_grid();
    g6[0] = Some(stack(1, 1, 0));
    assert_eq!(sfield(gu[4], "args"), (sl2.matches(&g6) as i32).to_string());
    checks += 1;

    let sl3 = ShapelessRecipe {
        ingredients: vec![Some(stack(1, 1, 2))],
        result: stack(13, 1, 0),
    };
    let mut g7 = empty_grid();
    g7[0] = Some(stack(1, 1, 2));
    assert_eq!(sfield(gu[5], "args"), (sl3.matches(&g7) as i32).to_string());
    checks += 1;

    // 尺寸判定
    let gz = case_lines(&json, "size");
    assert_eq!(
        sfield(gz[0], "args"),
        shaped.get_crafting_size().to_string()
    );
    assert_eq!(shaped.get_crafting_size(), SIZE_2X2);
    let sl_small = ShapelessRecipe {
        ingredients: vec![None; 3],
        result: stack(0, 0, 0),
    };
    assert_eq!(
        sfield(gz[1], "args"),
        sl_small.get_crafting_size().to_string()
    );
    let sl_big = ShapelessRecipe {
        ingredients: vec![None; 5],
        result: stack(0, 0, 0),
    };
    assert_eq!(
        sfield(gz[2], "args"),
        sl_big.get_crafting_size().to_string()
    );
    assert_eq!(sl_big.get_crafting_size(), SIZE_3X3);
    assert_eq!(sfield(gz[3], "args"), shaped.size().to_string());
    checks += 4;

    assert!(checks >= 15, "检查点过少: {checks}");
}
