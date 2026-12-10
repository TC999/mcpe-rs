//! 文本换行对拍（PORT-CLIENT-118，L0）。
use mc_client::word_wrap::{split_words, wrap_lines};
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
fn golden_word_wrap_matches_cpp() {
    let json = read_golden("client/word_wrap.json");
    let mut checks = 0usize;

    let gw = case_lines(&json, "words");
    let inputs = [
        "hello world",
        "  a  b   c  ",
        "one\ntwo\tthree\rfour",
        "single",
    ];
    for (i, s) in inputs.iter().enumerate() {
        let got = split_words(s).join("|");
        assert_eq!(sfield(gw[i], "args"), got, "words {i}");
        checks += 1;
    }

    let gr = case_lines(&json, "wrap");
    let cases = [
        ("aa bb cc dd", 70.0f32),
        ("aa bb cc dd", 200.0),
        ("aaaaaaaaaa bb", 50.0),
        ("aaa bbbb", 80.0),
    ];
    for (i, (text, w)) in cases.iter().enumerate() {
        let words = split_words(text);
        let lines = wrap_lines(&words, *w, |s| s.chars().count() as f32 * 10.0);
        let got = lines
            .iter()
            .map(|l| format!("[{l}]"))
            .collect::<Vec<_>>()
            .join("|");
        assert_eq!(sfield(gr[i], "args"), got, "wrap {i}");
        checks += 1;
    }

    assert!(checks >= 8, "检查点过少: {checks}");
}
