//! 输入事件分发对拍（PORT-CLIENT-025，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_input_cases()）。

use mc_client::input_dispatch::{
    dispatch_keys, dispatch_mouse, InputAction, InputState, KeyEventKind, MouseEventKind,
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

fn action_tag(a: InputAction) -> String {
    match a {
        InputAction::GuiClick(x, y) => format!("guiClick:{x},{y}"),
        InputAction::SelectSlot(s) => format!("select:{s}"),
        InputAction::SetKey(k, d) => format!("setKey:{k}:{}", d as i32),
        InputAction::GuiKeyPressed(k) => format!("guiKey:{k}"),
        InputAction::ToggleFlying(v) => format!("fly:{}", v as i32),
        InputAction::ToggleThirdPersonView => "third".to_string(),
        InputAction::ToggleAmbientOcclusion(v) => format!("ao:{}", v as i32),
        InputAction::SetViewDistance(v) => format!("vd:{v}"),
        InputAction::ToggleCreativeMode => "creative".to_string(),
        InputAction::AdvanceTime(t) => format!("time:{t}"),
        InputAction::ResetGraphics => "reset".to_string(),
        InputAction::Heal(h) => format!("heal:{h}"),
        InputAction::OpenArmorScreen => "armor".to_string(),
        InputAction::ReloadTextures => "reload".to_string(),
    }
}

#[test]
fn golden_input_matches_cpp() {
    let json = read_golden("client/input.json");
    let mut checks = 0usize;

    // 滚轮
    let gw = case_lines(&json, "wheel");
    for (i, (selected, dy)) in [(0, 1), (0, -1), (5, 3), (3, 9), (8, 1)].iter().enumerate() {
        let mut st = InputState {
            selected_slot: *selected,
            ..InputState::default()
        };
        let acts = dispatch_mouse(&mut st, &[MouseEventKind::Wheel(*dy)]);
        assert_eq!(
            sfield(gw[i], "args"),
            st.selected_slot.to_string(),
            "wheel {i}"
        );
        assert_eq!(acts, vec![InputAction::SelectSlot(st.selected_slot)]);
        checks += 1;
    }

    // 左键点击
    let gm = case_lines(&json, "mouse");
    for (i, (x, y)) in [(100, 200), (0, 0), (319, 239)].iter().enumerate() {
        let mut st = InputState::default();
        let acts = dispatch_mouse(&mut st, &[MouseEventKind::LeftDown(*x, *y)]);
        assert_eq!(sfield(gm[i], "args"), action_tag(acts[0]), "mouse {i}");
        checks += 1;
    }

    // 键盘脚本
    let gk = case_lines(&json, "keys");
    let keys = ['5', 'F', 'T', 'O', 'L', 'L', 'B', 'P', 'U', 'Y', '9', 'l'];
    let mut st = InputState::default();
    for (i, key) in keys.iter().enumerate() {
        let code = if *key == 'l' { 108 } else { *key as i32 };
        let acts = dispatch_keys(&mut st, &[KeyEventKind::Down(code)]);
        let mut tags: Vec<String> = Vec::new();
        for a in &acts {
            match a {
                InputAction::SetKey(_, _) => tags.push("setKey".to_string()),
                InputAction::GuiKeyPressed(_) => tags.push("guiKey".to_string()),
                InputAction::SelectSlot(_) => tags.push("select".to_string()),
                InputAction::ToggleFlying(_) => tags.push("fly".to_string()),
                InputAction::ToggleThirdPersonView => tags.push("third".to_string()),
                InputAction::ToggleAmbientOcclusion(_) => tags.push("ao".to_string()),
                InputAction::SetViewDistance(_) => tags.push("vd".to_string()),
                InputAction::ToggleCreativeMode => tags.push("creative".to_string()),
                InputAction::AdvanceTime(_) => tags.push("time".to_string()),
                InputAction::ResetGraphics => tags.push("reset".to_string()),
                InputAction::Heal(_) => tags.push("heal".to_string()),
                InputAction::OpenArmorScreen => tags.push("armor".to_string()),
                InputAction::ReloadTextures => tags.push("reload".to_string()),
                InputAction::GuiClick(_, _) => tags.push("guiClick".to_string()),
            }
        }
        let got = format!(
            "{}|sel={}|fly={}|np={}|third={}|ao={}|vd={}|creative={}|time={}|hp={}",
            tags.join(","),
            st.selected_slot,
            st.is_flying as i32,
            st.no_physics as i32,
            st.third_person_view as i32,
            st.ambient_occlusion as i32,
            st.view_distance,
            st.creative_mode as i32,
            st.level_time,
            st.health
        );
        assert_eq!(sfield(gk[i], "args"), got, "keys {i}");
        checks += 1;
    }

    // 抬起键只发 setKey
    let gu = case_lines(&json, "up");
    let mut st = InputState::default();
    let acts = dispatch_keys(&mut st, &[KeyEventKind::Up(70)]);
    assert_eq!(sfield(gu[0], "args"), "setKey");
    assert_eq!(acts.len(), 1);
    assert_eq!(acts[0], InputAction::SetKey(70, false));
    checks += 1;

    assert!(checks >= 15, "检查点过少: {checks}");
}
