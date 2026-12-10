//! 区块亮度对拍（PORT-CLIENT-114，L0）。
use mc_client::chunk_light::{is_sky_lit, raw_brightness};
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
fn golden_chunk_light_matches_cpp() {
    let json = read_golden("client/chunk_light.json");
    let mut checks = 0usize;

    let gr = case_lines(&json, "raw");
    let cases = [
        (15i32, 0i32, 0i32),
        (15, 0, 5),
        (10, 12, 0),
        (10, 5, 3),
        (0, 0, 3),
        (2, 0, 5),
    ];
    for (i, (sky, block, dampen)) in cases.iter().enumerate() {
        let r = raw_brightness(*sky, *block, *dampen);
        let got = format!("{}:{}", r.light, r.touched_sky as i32);
        assert_eq!(sfield(gr[i], "args"), got, "raw {i}");
        checks += 1;
    }

    let gs = case_lines(&json, "skylit");
    for (i, (sky, y)) in [(15i32, 64i32), (14, 64), (0, 128), (0, 127)]
        .iter()
        .enumerate()
    {
        assert_eq!(
            sfield(gs[i], "args"),
            (is_sky_lit(*sky, *y) as i32).to_string(),
            "skylit {i}"
        );
        checks += 1;
    }

    assert!(checks >= 10, "检查点过少: {checks}");
}
