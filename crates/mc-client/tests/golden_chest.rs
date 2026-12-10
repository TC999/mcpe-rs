//! 箱子屏对拍（PORT-CLIENT-034，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_chest_cases()）。

use mc_client::chest_screen::{add_to_container, handle_add_item, setup_layout, ItemView};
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

fn item(id: i32, count: i32) -> ItemView {
    ItemView {
        id,
        count,
        max_stack: 64,
    }
}

#[test]
fn golden_chest_matches_cpp() {
    let json = read_golden("gui/chest.json");
    let mut checks = 0usize;

    // 布局
    let gl = case_lines(&json, "layout");
    for (k, (w, h)) in [(320, 240), (480, 320), (330, 240)].iter().enumerate() {
        let l = setup_layout(*w, *h);
        let got = format!(
            "hdr={},{},{}x{}|hdrChest={},{},{}x{}|close={},{},{}x{}|inv={},{},{}x{}|chest={},{},{}x{}|bbox={},{},{}x{}",
            l.header.x, l.header.y, l.header.w, l.header.h,
            l.header_chest.x, l.header_chest.y, l.header_chest.w, l.header_chest.h,
            l.close.x, l.close.y, l.close.w, l.close.h,
            l.inventory_pane.x, l.inventory_pane.y, l.inventory_pane.w, l.inventory_pane.h,
            l.chest_pane.x, l.chest_pane.y, l.chest_pane.w, l.chest_pane.h,
            l.panes_bbox.x, l.panes_bbox.y, l.panes_bbox.w, l.panes_bbox.h
        );
        assert_eq!(sfield(gl[k], "args"), got, "layout {k}");
        checks += 1;
    }

    // 堆叠合并
    let gm = case_lines(&json, "merge");
    let cases: [(&[Option<ItemView>], ItemView); 3] = [
        (&[Some(item(10, 5)), None], item(10, 10)),
        (&[Some(item(10, 60)), Some(item(10, 60))], item(10, 10)),
        (&[Some(item(10, 64)), None], item(10, 100)),
    ];
    for (i, (slots, it)) in cases.iter().enumerate() {
        let mut c = slots.to_vec();
        let left = add_to_container(&mut c, *it);
        let s = c
            .iter()
            .map(|s| match s {
                Some(v) => format!("{}@{}", v.id, v.count),
                None => "0@0".to_string(),
            })
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            sfield(gm[i], "args"),
            format!("{s}|left={left}"),
            "merge {i}"
        );
        checks += 1;
    }

    // handleAddItem
    let gh = case_lines(&json, "handle");
    struct H {
        src: i32,
        percent: i32,
        held: i32,
        free: usize,
        existing: Option<ItemView>,
    }
    let hs = [
        H {
            src: 10,
            percent: 50,
            held: 500,
            free: 2,
            existing: None,
        },
        H {
            src: 10,
            percent: 50,
            held: 100,
            free: 2,
            existing: None,
        },
        H {
            src: 10,
            percent: 0,
            held: 500,
            free: 2,
            existing: None,
        },
        H {
            src: 10,
            percent: 100,
            held: 500,
            free: 0,
            existing: Some(item(10, 60)),
        },
        H {
            src: 10,
            percent: 100,
            held: 500,
            free: 1,
            existing: None,
        },
        H {
            src: 100,
            percent: 99,
            held: 500,
            free: 2,
            existing: None,
        },
        H {
            src: 10,
            percent: 50,
            held: 250,
            free: 2,
            existing: None,
        },
        H {
            src: 10,
            percent: 100,
            held: 500,
            free: 0,
            existing: Some(item(10, 64)),
        },
    ];
    for (i, h) in hs.iter().enumerate() {
        let mut to: Vec<Option<ItemView>> = Vec::new();
        if let Some(e) = h.existing {
            to.push(Some(e));
        }
        for _ in 0..h.free {
            to.push(None);
        }
        let item = if i == 4 {
            Some(ItemView {
                id: 10,
                count: h.src,
                max_stack: 10,
            })
        } else {
            Some(item(10, h.src))
        };
        let r = handle_add_item(&mut to, item, h.percent, h.held);
        let wanted = {
            let w = h.src * h.percent / 100;
            if w == 0 || h.held < 200 {
                1
            } else {
                w
            }
        };
        let got = format!(
            "{}:{}:{}:{}",
            r.added as i32,
            r.source_left,
            r.moved,
            wanted - r.moved
        );
        assert_eq!(sfield(gh[i], "args"), got, "handle {i}");
        checks += 1;
    }

    assert!(checks >= 10, "检查点过少: {checks}");
}
