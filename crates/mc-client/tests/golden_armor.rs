//! 盔甲屏对拍（PORT-CLIENT-032，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_armor_cases()）。

use mc_client::armor_screen::{setup_positions, ArmorClick, ArmorState, ItemView};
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

fn armor(id: i32, slot: i32) -> ItemView {
    ItemView {
        is_armor: true,
        armor_slot: slot,
        id,
    }
}

fn plain(id: i32) -> ItemView {
    ItemView {
        is_armor: false,
        armor_slot: 0,
        id,
    }
}

#[test]
fn golden_armor_matches_cpp() {
    let json = read_golden("gui/armor.json");
    let mut checks = 0usize;

    // 布局
    let gl = case_lines(&json, "layout");
    for (k, (w, h)) in [(320, 240), (480, 320)].iter().enumerate() {
        let l = setup_positions(*w, *h);
        let buttons = l
            .armor_buttons
            .iter()
            .map(|b| format!("{},{},{}x{}", b.x, b.y, b.w, b.h))
            .collect::<Vec<_>>()
            .join(";");
        let got = format!(
            "pane={},{},{}x{}|{}|bg={},{},{}x{}|slot={}x{}|frame={}x{}",
            l.pane.x,
            l.pane.y,
            l.pane.w,
            l.pane.h,
            buttons,
            l.player_bg.x,
            l.player_bg.y,
            l.player_bg.w,
            l.player_bg.h,
            l.gui_slot_size.0,
            l.gui_slot_size.1,
            l.pane_frame_size.0,
            l.pane_frame_size.1
        );
        assert_eq!(sfield(gl[k], "args"), got, "layout {k}");
        checks += 1;
    }

    // updateItems 过滤（仅从快捷栏之后收集盔甲）
    let gu = case_lines(&json, "update_items");
    let mut inv = vec![None; 12];
    let items = [
        Some(plain(1)),
        Some(armor(10, 0)),
        Some(armor(11, 1)),
        Some(plain(2)),
        Some(armor(12, 2)),
        Some(plain(3)),
        Some(armor(13, 3)),
        Some(armor(14, 0)),
        Some(plain(4)),
        Some(plain(5)),
        Some(armor(15, 1)),
        Some(plain(6)),
    ];
    inv.copy_from_slice(&items);
    let s = ArmorState::new(inv);
    let got = format!(
        "{}:{}:{}",
        s.armor_items.len(),
        s.armor_items.first().map(|v| *v as i32).unwrap_or(-1),
        s.armor_items
            .first()
            .and_then(|i| s.inventory[*i])
            .map(|v| v.id)
            .unwrap_or(-1)
    );
    assert_eq!(sfield(gu[0], "args"), got, "update_items");
    checks += 1;

    // addItem：装备并把旧装备放回空槽
    let ga = case_lines(&json, "add_item");
    let mut inv = vec![None; 12];
    inv[9] = Some(armor(10, 0));
    let mut st = ArmorState::new(inv);
    st.armor[0] = Some(armor(20, 0));
    let ret = st.add_item(0);
    assert_eq!(
        sfield(ga[0], "args"),
        format!(
            "{}:{}:{}:{}:{}",
            ret as i32,
            st.armor[0].map(|v| v.id).unwrap_or(-1),
            st.inventory[9].map(|v| v.id).unwrap_or(-1),
            st.inventory
                .iter()
                .position(|s| s.is_none())
                .map(|v| v as i32)
                .unwrap_or(-1),
            st.dropped.first().map(|v| v.id).unwrap_or(-1)
        ),
        "add_item"
    );
    checks += 1;

    // takeAndClearSlot：背包已满 → 丢弃
    let gt = case_lines(&json, "take_full");
    let mut st = ArmorState::new(vec![Some(plain(7)); 12]);
    st.armor[0] = Some(armor(20, 0));
    st.take_and_clear_slot(0);
    let got = format!(
        "{}:{}:{}",
        st.armor[0].map(|v| v.id).unwrap_or(-1),
        st.dropped.first().map(|v| v.id).unwrap_or(-1),
        st.do_recreate_pane as i32
    );
    assert_eq!(sfield(gt[0], "args"), got, "take_full");
    checks += 1;

    // canMoveToSlot
    let gc = case_lines(&json, "can_move");
    let combos = [(true, 0, 0), (true, 1, 0), (false, 0, 0), (true, 3, 3)];
    for (i, (is_armor, slot, want)) in combos.iter().enumerate() {
        let item = ItemView {
            is_armor: *is_armor,
            armor_slot: *slot,
            id: 0,
        };
        assert_eq!(
            sfield(gc[i], "args"),
            (ArmorState::can_move_to_slot(*want, item) as i32).to_string(),
            "can_move {i}"
        );
        checks += 1;
    }

    // 点击
    let gk = case_lines(&json, "click");
    let mut st = ArmorState::new(vec![None; 12]);
    st.armor[0] = Some(armor(20, 0));
    for (i, id) in [4, 0, 3, 5, 1, 2].iter().enumerate() {
        let got = match st.button_clicked(*id) {
            ArmorClick::Close => "close".to_string(),
            ArmorClick::TakeSlot(s) => format!("take:{s}"),
            ArmorClick::None => "none".to_string(),
        };
        assert_eq!(sfield(gk[i], "args"), got, "click {i}");
        checks += 1;
    }

    assert!(checks >= 15, "检查点过少: {checks}");
}
