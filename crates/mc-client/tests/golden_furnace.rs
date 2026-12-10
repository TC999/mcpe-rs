//! 熔炉屏对拍（PORT-CLIENT-033，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_furnace_cases()）。

use mc_client::furnace_screen::{
    setup_positions, FurnaceState, ItemView, SLOT_FUEL, SLOT_INGREDIENT, SLOT_RESULT,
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

fn item(id: i32, count: i32, is_fuel: bool, has_recipe: bool) -> ItemView {
    ItemView {
        id,
        count,
        max_stack: 64,
        is_fuel,
        has_recipe,
    }
}

#[test]
fn golden_furnace_matches_cpp() {
    let json = read_golden("gui/furnace.json");
    let mut checks = 0usize;

    // 布局
    let gl = case_lines(&json, "layout");
    for (k, (w, h)) in [(320, 240), (480, 320)].iter().enumerate() {
        let l = setup_positions(*w, *h, 20, 20);
        let got = format!(
            "pane={},{},{}x{}|ing={},{}|fuel={},{}|res={},{}|desc={}|marker={}x{}|close={},{}",
            l.pane.x,
            l.pane.y,
            l.pane.w,
            l.pane.h,
            l.ingredient.x,
            l.ingredient.y,
            l.fuel.x,
            l.fuel.y,
            l.result.x,
            l.result.y,
            bits(l.desc_width),
            l.slot_marker_size.0,
            l.slot_marker_size.1,
            l.close.x,
            l.close.y
        );
        assert_eq!(sfield(gl[k], "args"), got, "layout {k}");
        checks += 1;
    }

    // updateItems：燃料优先、按 id 去重
    let gu = case_lines(&json, "update_items");
    let mut inv = vec![None; 12];
    inv[0] = Some(item(100, 9, true, false));
    inv[1] = Some(item(200, 9, false, true));
    inv[9] = Some(item(100, 3, true, false));
    inv[10] = Some(item(200, 5, false, true));
    inv[11] = Some(item(300, 1, false, false));
    let mut st = FurnaceState::default();
    st.update_items(
        &inv,
        &[item(100, 0, true, false)],
        &[item(200, 0, false, true), item(100, 0, true, false)],
    );
    let mut got = st.inventory_items.len().to_string();
    for (id, slot) in st.inventory_items.iter().zip(st.inventory_slots.iter()) {
        got.push_str(&format!(":{}@{}", id.id, slot));
    }
    assert_eq!(sfield(gu[0], "args"), got, "update_items");
    checks += 1;

    // isAllowed / canMoveToFurnace
    let ga = case_lines(&json, "allowed");
    let gc = case_lines(&json, "can_move");
    let cases = [
        (SLOT_FUEL, true, false, true, 0, 64),
        (SLOT_FUEL, false, true, true, 0, 64),
        (SLOT_INGREDIENT, false, true, true, 0, 64),
        (SLOT_INGREDIENT, true, false, true, 0, 64),
        (SLOT_FUEL, true, false, false, 64, 64),
        (SLOT_FUEL, true, false, false, 63, 64),
    ];
    for (i, (sel, is_fuel, has_recipe, empty, count, max)) in cases.iter().enumerate() {
        let mut st = FurnaceState {
            selected_slot: *sel,
            inventory_items: vec![item(100, 1, *is_fuel, *has_recipe)],
            furnace_slot: if *empty {
                None
            } else {
                Some(ItemView {
                    id: 100,
                    count: *count,
                    max_stack: *max,
                    is_fuel: true,
                    has_recipe: false,
                })
            },
            ..FurnaceState::default()
        };
        assert_eq!(
            sfield(ga[i], "args"),
            (st.is_allowed(0) as i32).to_string(),
            "allowed {i}"
        );
        assert_eq!(
            sfield(gc[i], "args"),
            (st.can_move_to_furnace(0) as i32).to_string(),
            "can_move {i}"
        );
        st.do_recreate_pane = false;
        checks += 2;
    }

    // 点击选中与取下
    let gk = case_lines(&json, "click");
    let mut st = FurnaceState {
        selected_slot: -1,
        ..FurnaceState::default()
    };
    for (i, slot) in [
        SLOT_FUEL,
        SLOT_FUEL,
        SLOT_RESULT,
        SLOT_INGREDIENT,
        SLOT_INGREDIENT,
        3,
    ]
    .iter()
    .enumerate()
    {
        let take = st.button_clicked(*slot);
        assert_eq!(
            sfield(gk[i], "args"),
            format!("{}:{}", st.selected_slot, take as i32),
            "click {i}"
        );
        checks += 1;
    }

    assert!(checks >= 18, "检查点过少: {checks}");
}
