//! 选项存取与开关按钮对拍（PORT-CLIENT-031，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_option_io_cases()）。

use mc_client::option_button::OptionButton;
use mc_client::options::{init_default_values, Options};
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
fn golden_option_io_matches_cpp() {
    let json = read_golden("client/option_io.json");
    let mut checks = 0usize;

    // getter 矩阵
    let gg = case_lines(&json, "getters");
    let o: Options = init_default_values(false, 3.5);
    for (i, line) in gg.iter().enumerate().take(20) {
        let got = format!(
            "{}:{}:{}",
            o.get_int_value(i),
            bits(o.get_progress_value(i)),
            o.get_boolean_value(i) as i32
        );
        assert_eq!(sfield(line, "args"), got, "getters {i}");
        checks += 1;
    }

    // toggle 两次回归
    let gt = case_lines(&json, "toggle_twice");
    let order = [2usize, 4, 11, 5, 12, 13, 14, 15, 16, 17, 18, 6, 7, 8, 9, 10];
    let fields = [
        "invert",
        "viewDistance",
        "guiScale",
        "bob",
        "third",
        "hideGui",
        "serverVisible",
        "lefty",
        "touch",
        "joypad",
        "vibration",
        "anaglyph",
        "limitFps",
        "difficulty",
        "fancy",
        "ao",
    ];
    for (i, idx) in order.iter().enumerate() {
        let mut o = init_default_values(false, 3.5);
        assert!(o.toggle(*idx, 1));
        assert!(o.toggle(*idx, 1));
        let got = format!(
            "{}:{}:{}:{}:{}",
            fields[i],
            o.view_distance,
            o.gui_scale,
            o.difficulty,
            (o.get_boolean_value(*idx)) as i32
        );
        assert_eq!(sfield(gt[i], "args"), got, "toggle_twice {i}");
        checks += 1;
    }

    // set 后 get 往返
    let gsf = case_lines(&json, "set_float");
    for (i, (idx, v)) in [(0usize, 0.25f32), (1, 0.75), (3, 0.5), (19, 3.25)]
        .iter()
        .enumerate()
    {
        let mut o = init_default_values(false, 3.5);
        assert!(o.set_float(*idx, *v));
        assert_eq!(
            sfield(gsf[i], "args"),
            bits(o.get_progress_value(*idx)),
            "set_float {i}"
        );
        checks += 1;
    }

    let gsi = case_lines(&json, "set_int");
    let mut o = init_default_values(false, 3.5);
    assert!(o.set_int(8, 0));
    assert_eq!(sfield(gsi[0], "args"), format!("1:{}", o.get_int_value(8)));
    assert!(!o.set_int(9, 1));
    assert_eq!(sfield(gsi[1], "args"), format!("0:{}", o.get_int_value(8)));
    checks += 2;

    let gtu = case_lines(&json, "toggle_unknown");
    let mut o = init_default_values(false, 3.5);
    assert_eq!(sfield(gtu[0], "args"), (o.toggle(20, 1) as i32).to_string());
    checks += 1;

    // 浮点开关按钮（SOUND: on=1/off=0）
    let gf = case_lines(&json, "opt_float");
    let mut o = init_default_values(false, 3.5);
    let mut b = OptionButton::new_float(1, 1.0, 0.0);
    b.update_image(&o);
    let mut seq = String::new();
    for _ in 0..3 {
        b.toggle(&mut o);
        if !seq.is_empty() {
            seq.push('|');
        }
        seq.push_str(&format!("{}:{}", bits(b.current), b.second_image as i32));
    }
    assert_eq!(sfield(gf[0], "args"), seq, "opt_float");
    checks += 1;

    // 布尔开关按钮（INVERT_MOUSE）
    let gb = case_lines(&json, "opt_bool");
    let mut o = init_default_values(false, 3.5);
    let mut b = OptionButton::new_bool(2);
    b.update_image(&o);
    let mut seq = String::new();
    for _ in 0..2 {
        b.toggle(&mut o);
        if !seq.is_empty() {
            seq.push('|');
        }
        seq.push_str(&(b.second_image as i32).to_string());
    }
    assert_eq!(sfield(gb[0], "args"), seq, "opt_bool");
    checks += 1;

    assert!(checks >= 30, "检查点过少: {checks}");
}
