//! 挂画放置对拍（PORT-CLIENT-044，L0）。
use mc_client::hanging_item::{facing_dir, hanging_use_on};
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
fn golden_hanging_matches_cpp() {
    let json = read_golden("client/hanging.json");
    let mut checks = 0usize;

    let gf = case_lines(&json, "facing");
    for (i, face) in (0..6).enumerate() {
        let got = facing_dir(face)
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-1".to_string());
        assert_eq!(sfield(gf[i], "args"), got, "facing {i}");
        checks += 1;
    }

    let gh = case_lines(&json, "hanging");
    let cases: [(i32, bool, bool); 6] = [
        (0, true, false),
        (1, true, false),
        (2, true, false),
        (3, false, false),
        (4, true, true),
        (5, true, false),
    ];
    for (i, (face, survives, _client)) in cases.iter().enumerate() {
        let (ok, consume) = hanging_use_on(*face, *survives);
        assert_eq!(
            sfield(gh[i], "args"),
            format!("{}:{}", ok as i32, consume as i32),
            "hanging {i}"
        );
        checks += 1;
    }

    assert!(checks >= 10, "检查点过少: {checks}");
}
