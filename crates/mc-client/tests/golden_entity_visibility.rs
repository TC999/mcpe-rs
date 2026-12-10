//! 实体可见性对拍（PORT-CLIENT-038，L0）。
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_entity_visibility_cases()）。

use mc_client::entity_visibility::{should_render, should_render_at_sqr_distance, Aabb};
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

const WIDE: Aabb = Aabb {
    x0: 0.0,
    y0: 0.0,
    z0: 0.0,
    x1: 4.0,
    y1: 1.0,
    z1: 4.0,
};
const TINY: Aabb = Aabb {
    x0: 0.0,
    y0: 0.0,
    z0: 0.0,
    x1: 0.6,
    y1: 1.8,
    z1: 0.6,
};

#[test]
fn golden_entity_visibility_matches_cpp() {
    let json = read_golden("client/entity_visibility.json");
    let mut checks = 0usize;

    let gg = case_lines(&json, "getsize");
    assert_eq!(sfield(gg[0], "args"), bits(WIDE.get_size()));
    assert_eq!(sfield(gg[1], "args"), bits(TINY.get_size()));
    let negbox = Aabb {
        x0: 0.0,
        y0: 0.0,
        z0: 0.0,
        x1: -4.0,
        y1: -1.0,
        z1: -4.0,
    };
    assert_eq!(sfield(gg[2], "args"), bits(negbox.get_size()));
    checks += 2;

    let gd = case_lines(&json, "dist");
    let dist_cases: [(f32, f32, f32, f32, f32, f32); 5] = [
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0, 10.0, 0.0, 10.0),
        (0.0, 0.0, 0.0, 0.0, 200.0, 0.0),
        (0.0, 0.0, 0.0, 5.0, 0.0, 5.0),
        (0.0, 0.0, 0.0, 150.0, 0.0, 150.0),
    ];
    for (i, (cx, cy, cz, x, y, z)) in dist_cases.iter().enumerate() {
        let r = should_render(*cx, *cy, *cz, *x, *y, *z, &WIDE, 1.0);
        assert_eq!(sfield(gd[i], "args"), (r as i32).to_string(), "dist {i}");
        checks += 1;
    }

    let gs = case_lines(&json, "scale");
    assert_eq!(
        sfield(gs[0], "args"),
        (should_render(0.0, 0.0, 0.0, 0.0, 100.0, 0.0, &WIDE, 0.5) as i32).to_string()
    );
    assert_eq!(
        sfield(gs[1], "args"),
        (should_render(0.0, 0.0, 0.0, 0.0, 90.0, 0.0, &WIDE, 0.5) as i32).to_string()
    );
    checks += 2;

    let gt = case_lines(&json, "tiny");
    assert_eq!(
        sfield(gt[0], "args"),
        (should_render(0.0, 0.0, 0.0, 0.0, 63.0, 0.0, &TINY, 1.0) as i32).to_string()
    );
    assert_eq!(
        sfield(gt[1], "args"),
        (should_render(0.0, 0.0, 0.0, 0.0, 65.0, 0.0, &TINY, 1.0) as i32).to_string()
    );
    checks += 2;

    let gb = case_lines(&json, "boundary");
    assert_eq!(
        sfield(gb[0], "args"),
        (should_render(0.0, 0.0, 0.0, 0.0, 192.0, 0.0, &WIDE, 1.0) as i32).to_string()
    );
    let threshold = WIDE.get_size() * 64.0;
    assert!(!should_render_at_sqr_distance(
        threshold * threshold,
        &WIDE,
        1.0
    ));
    assert!(should_render_at_sqr_distance(
        threshold * threshold - 1.0,
        &WIDE,
        1.0
    ));
    checks += 3;

    assert!(checks >= 11, "检查点过少: {checks}");
}
