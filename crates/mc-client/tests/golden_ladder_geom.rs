//! 梯子几何对拍（PORT-CLIENT-084，L0）。
use mc_client::ladder_geom::{ladder_quad, LADDER_R};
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

fn quad_str(q: &[(f32, f32, f32); 4]) -> String {
    q.iter()
        .map(|v| format!("{},{},{}", bits(v.0), bits(v.1), bits(v.2)))
        .collect::<Vec<_>>()
        .join("|")
}

#[test]
fn golden_ladder_geom_matches_cpp() {
    let json = read_golden("client/ladder_geom.json");
    let mut checks = 0usize;

    assert_eq!(LADDER_R, 0.05);
    for (face, case) in [(5i32, "quad5"), (4, "quad4"), (3, "quad3"), (2, "quad2")].iter() {
        let g = case_lines(&json, case);
        let q = ladder_quad(*face, 3.0, 5.0, 7.0).expect("朝向应存在");
        assert_eq!(sfield(g[0], "args"), quad_str(&q), "{case}");
        checks += 1;
    }

    // 非法朝向
    assert!(ladder_quad(0, 3.0, 5.0, 7.0).is_none());
    assert!(ladder_quad(1, 3.0, 5.0, 7.0).is_none());
    checks += 1;

    assert!(checks >= 5, "检查点过少: {checks}");
}
