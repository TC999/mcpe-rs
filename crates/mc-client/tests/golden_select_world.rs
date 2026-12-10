//! 选择世界屏逻辑对拍（PORT-CLIENT-023，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_select_world_cases()）。

use mc_client::select_world::{
    GameType, LevelSummary, SelectWorldScreen, SwClick, STATE_CREATEWORLD, STATE_DEFAULT,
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

#[test]
fn golden_select_world_matches_cpp() {
    let json = read_golden("gui/select_world.json");
    let mut checks = 0usize;

    // 装配
    let s = SelectWorldScreen::new(320, 240);
    let got = format!(
        "{}:{}:{}x{}:{}|{}:{}:{}x{}:{}|{}:{}:{}x{}:{}|{}:{}:{}x{}:{}",
        s.delete.id,
        s.delete.msg,
        s.delete.width,
        s.delete.height,
        s.delete.active as i32,
        s.create.id,
        s.create.msg,
        s.create.width,
        s.create.height,
        s.create.active as i32,
        s.back.id,
        s.back.msg,
        s.back.width,
        s.back.height,
        s.back.active as i32,
        s.world_view.id,
        s.world_view.msg,
        s.world_view.width,
        s.world_view.height,
        s.world_view.active as i32
    );
    assert_eq!(
        sfield(case_lines(&json, "compose")[0], "args"),
        got,
        "compose"
    );
    checks += 1;

    // 布局
    let gl = case_lines(&json, "layout");
    for (k, (w, h)) in [(320, 240), (480, 320)].iter().enumerate() {
        let mut s = SelectWorldScreen::new(*w, *h);
        s.setup_positions();
        let got = format!(
            "{}|del={}|create={}|back={}|w={}",
            h - 28,
            s.delete.x,
            s.create.x,
            s.back.x,
            s.create.width
        );
        assert_eq!(sfield(gl[k], "args"), got, "layout {k}");
        checks += 1;
    }

    // 唯一名
    let gu = case_lines(&json, "unique");
    let mut s = SelectWorldScreen::new(320, 240);
    s.levels = vec![
        LevelSummary {
            id: "world".into(),
            name: "world".into(),
        },
        LevelSummary {
            id: "world-".into(),
            name: "world-".into(),
        },
        LevelSummary {
            id: "world--".into(),
            name: "world--".into(),
        },
    ];
    assert_eq!(sfield(gu[0], "args"), s.unique_level_name("world"));
    assert_eq!(sfield(gu[1], "args"), s.unique_level_name("fresh"));
    assert_eq!(s.unique_level_name("world"), "world---");
    checks += 2;

    // 创建请求
    let gc = case_lines(&json, "create");
    let cases: [(&[&str], Vec<&str>); 10] = [
        (&["My World"], vec![]),
        (&["  a/b:c  "], vec![]),
        (&["///"], vec![]),
        (&["///"], vec!["no_name"]),
        (&["n", "123abc"], vec![]),
        (&["n", "abc"], vec![]),
        (&["n", ""], vec![]),
        (&["n", " 42 "], vec![]),
        (&["n", "1", "survival"], vec![]),
        (&["n", "1", "creative"], vec![]),
    ];
    for (i, (input, ids)) in cases.iter().enumerate() {
        let mut s = SelectWorldScreen::new(320, 240);
        s.levels = ids
            .iter()
            .map(|id| LevelSummary {
                id: id.to_string(),
                name: id.to_string(),
            })
            .collect();
        let owned: Vec<String> = input.iter().map(|v| v.to_string()).collect();
        let req = s.parse_create_request(&owned, 1000);
        let gt = if req.game_type == GameType::Creative {
            "creative"
        } else {
            "survival"
        };
        let got = format!("{}|{}|{}|{}", req.level_id, req.level_name, req.seed, gt);
        assert_eq!(sfield(gc[i], "args"), got, "create {i}");
        checks += 1;
    }

    // 删除可用性
    let gd = case_lines(&json, "delete_active");
    let combos: [(usize, i32); 3] = [(0, 0), (2, 0), (2, 2)];
    for (i, (count, sel)) in combos.iter().enumerate() {
        let mut s = SelectWorldScreen::new(320, 240);
        s.levels = (0..*count)
            .map(|k| LevelSummary {
                id: format!("w{k}"),
                name: format!("w{k}"),
            })
            .collect();
        s.selected_item = *sel;
        s.update_delete_active();
        assert_eq!(
            sfield(gd[i], "args"),
            (s.delete.active as i32).to_string(),
            "delete_active {i}"
        );
        checks += 1;
    }

    // 点击序列
    let gk = case_lines(&json, "click");
    let mut s = SelectWorldScreen::new(320, 240);
    s.levels = vec![
        LevelSummary {
            id: "a".into(),
            name: "a".into(),
        },
        LevelSummary {
            id: "b".into(),
            name: "b".into(),
        },
    ];
    s.selected_item = 1;
    let ids = [2, 2, 1, 3, 4, 1, 9];
    for (i, id) in ids.iter().enumerate() {
        if i == 5 {
            s.selected_item = -1;
        }
        let act = match s.button_clicked(*id) {
            SwClick::Create => "create",
            SwClick::Delete => "delete",
            SwClick::Back => "back",
            SwClick::WorldView => "worldview",
            SwClick::None => "none",
        };
        assert_eq!(
            sfield(gk[i], "args"),
            format!("{act}:state={}", s.state),
            "click {i}"
        );
        checks += 1;
    }
    assert_eq!(s.state, STATE_CREATEWORLD);
    assert_ne!(s.state, STATE_DEFAULT);

    // 返回键与左右键
    let gb = case_lines(&json, "back");
    let s = SelectWorldScreen::new(320, 240);
    let (r1, act1) = s.handle_back_event(true);
    let (r2, act2) = s.handle_back_event(false);
    assert_eq!(
        sfield(gb[0], "args"),
        format!("{}:{}", r1 as i32, act1 as i32)
    );
    assert_eq!(
        sfield(gb[1], "args"),
        format!("{}:{}", r2 as i32, act2 as i32)
    );
    checks += 2;

    let gkeys = case_lines(&json, "keys");
    let mut s = SelectWorldScreen::new(320, 240);
    s.world_view.selected = true;
    assert_eq!(
        sfield(gkeys[0], "args"),
        s.key_pressed(37, 37, 39).to_string()
    );
    assert_eq!(
        sfield(gkeys[1], "args"),
        s.key_pressed(39, 37, 39).to_string()
    );
    s.world_view.selected = false;
    assert_eq!(
        sfield(gkeys[2], "args"),
        s.key_pressed(37, 37, 39).to_string()
    );
    checks += 3;

    assert!(checks >= 30, "检查点过少: {checks}");
}
