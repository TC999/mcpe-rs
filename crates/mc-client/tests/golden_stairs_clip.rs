//! 楼梯碰撞对拍（PORT-CLIENT-090，L0）。
use mc_client::stairs_clip::{dead_spaces, select_clip};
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
fn golden_stairs_clip_matches_cpp() {
    let json = read_golden("client/stairs_clip.json");
    let mut checks = 0usize;

    let gd = case_lines(&json, "dead");
    for data in 0..8i32 {
        let d = dead_spaces(data);
        assert_eq!(
            sfield(gd[data as usize], "args"),
            format!("{}:{}", d[0], d[1]),
            "dead {data}"
        );
        checks += 1;
    }

    let gs = case_lines(&json, "select");
    // 用例 0/1：全命中 dist=1..8
    let hits_full: [(bool, f64); 8] = [
        (true, 1.0),
        (true, 2.0),
        (true, 3.0),
        (true, 4.0),
        (true, 5.0),
        (true, 6.0),
        (true, 7.0),
        (true, 8.0),
    ];
    for (i, dead) in [[2usize, 6], [1, 5]].iter().enumerate() {
        let got = select_clip(&hits_full, *dead)
            .map(|v| v as i32)
            .unwrap_or(-1);
        assert_eq!(sfield(gs[i], "args"), got.to_string(), "select {i}");
        checks += 1;
    }
    // 用例 2：只有 1,5 命中且被屏蔽
    let hits3: [(bool, f64); 8] = [
        (false, 0.0),
        (true, 5.0),
        (false, 0.0),
        (false, 0.0),
        (false, 0.0),
        (true, 6.0),
        (false, 0.0),
        (false, 0.0),
    ];
    let got = select_clip(&hits3, [1, 5]).map(|v| v as i32).unwrap_or(-1);
    assert_eq!(sfield(gs[2], "args"), got.to_string(), "select 2");
    // 用例 3：全 dist=0
    let hits4: [(bool, f64); 8] = [(true, 0.0); 8];
    let got = select_clip(&hits4, [0, 1]).map(|v| v as i32).unwrap_or(-1);
    assert_eq!(sfield(gs[3], "args"), got.to_string(), "select 3");
    checks += 2;

    assert!(checks >= 12, "检查点过少: {checks}");
}
