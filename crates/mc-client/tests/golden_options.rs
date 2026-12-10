//! 选项数据层对拍（PORT-CLIENT-019，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_options_cases()）。

use mc_client::options::{init_default_values, read_bool, read_float, read_int, Options, OPTIONS};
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

#[test]
fn golden_options_matches_cpp() {
    let json = read_golden("client/options.json");
    let mut checks = 0usize;

    let gt = case_lines(&json, "table");
    for (i, o) in OPTIONS.iter().enumerate() {
        let got = format!(
            "{}:{}:{}:{}:{}",
            o.ordinal,
            o.caption,
            o.is_progress as i32,
            o.is_boolean as i32,
            o.is_int() as i32
        );
        assert_eq!(sfield(gt[i], "args"), got, "table {i}");
        checks += 1;
    }

    let gb = case_lines(&json, "read_bool");
    for (i, s) in [
        "true", "1", "YES", "false", "0", "NO", "TRUE", "yes", "", "maybe",
    ]
    .iter()
    .enumerate()
    {
        let (ok, v) = match read_bool(s) {
            Some(v) => (1, v as i32),
            None => (0, 0),
        };
        assert_eq!(sfield(gb[i], "args"), format!("{ok}:{v}"), "read_bool {i}");
        checks += 1;
    }

    let gi = case_lines(&json, "read_int");
    for (i, s) in [
        "5", "-3", "42abc", "abc", "true", "NO", "007", "+9", "3.9", "",
    ]
    .iter()
    .enumerate()
    {
        let (ok, v) = match read_int(s) {
            Some(v) => (1, v),
            None => (0, 0),
        };
        assert_eq!(sfield(gi[i], "args"), format!("{ok}:{v}"), "read_int {i}");
        checks += 1;
    }

    let gf = case_lines(&json, "read_float");
    for (i, s) in [
        "0.5", "-2.25", "3.5x", "x", "true", "NO", "1e3", ".75", "-", "",
    ]
    .iter()
    .enumerate()
    {
        let (ok, v) = match read_float(s) {
            Some(v) => (1, bits(v)),
            None => (0, bits(0.0)),
        };
        assert_eq!(sfield(gf[i], "args"), format!("{ok}:{v}"), "read_float {i}");
        checks += 1;
    }
    let ga = case_lines(&json, "apply");
    let kvs: [(&str, &str, bool); 13] = [
        ("mp_username", "Alex", false),
        ("mp_server_visible_default", "false", false),
        ("ctrl_sensitivity", "0.7", false),
        ("ctrl_invertmouse", "1", false),
        ("ctrl_islefthanded", "YES", false),
        ("ctrl_usetouchjoypad", "true", false),
        ("ctrl_usetouchjoypad", "true", true),
        ("feedback_vibration", "0", false),
        ("gfx_fancygraphics", "false", false),
        ("gfx_lowquality", "true", false),
        ("game_difficulty", "3", false),
        ("game_difficulty", "0", false),
        ("unknown_key", "x", false),
    ];
    let mut o: Options = init_default_values(false, 3.5);
    o.use_touch_screen = true;
    for (i, (k, v, touch)) in kvs.iter().enumerate() {
        let name = applied_name(o.apply_option(k, v, *touch));
        let diff = match o.difficulty {
            2 => "normal",
            0 => "peaceful",
            _ => "other",
        };
        let got = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}",
            name,
            o.username,
            o.server_visible as i32,
            o.invert_y_mouse as i32,
            o.is_left_handed as i32,
            o.is_joy_touch_area as i32,
            o.destroy_vibration as i32,
            o.fancy_graphics as i32,
            diff
        );
        assert_eq!(sfield(ga[i], "args"), got, "apply {i}");
        checks += 1;
    }

    assert!(checks >= 40, "检查点过少: {checks}");
}

fn applied_name(a: mc_client::options::Applied) -> &'static str {
    use mc_client::options::Applied;
    match a {
        Applied::Username => "username",
        Applied::ServerVisible => "server_visible",
        Applied::Sensitivity => "sensitivity",
        Applied::InvertMouse => "invert_mouse",
        Applied::LeftHanded => "left_handed",
        Applied::TouchJoypad => "touch_joypad",
        Applied::FeedbackVibration => "feedback_vibration",
        Applied::Fancy => "fancy",
        Applied::LowQuality => "low_quality",
        Applied::Difficulty => "difficulty",
        Applied::Unknown => "unknown",
    }
}

#[test]
fn defaults_and_keys() {
    let o = init_default_values(true, 3.5);
    assert!(!o.use_touch_screen);
    assert_eq!(o.view_distance, 2);
    assert!(o.fancy_graphics);
    assert_eq!(o.difficulty, 2);

    let o2 = init_default_values(false, 3.5);
    assert!(o2.use_touch_screen);

    let mut o3 = init_default_values(false, 3.5);
    o3.apply_option("gfx_lowquality", "true", false);
    assert_eq!(o3.view_distance, 3);
    assert!(!o3.fancy_graphics);
}
