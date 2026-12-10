//! 熔炉 tick 对拍（PORT-CLIENT-052，L0）。
use mc_client::furnace_entity::{FurnaceEntity, BURN_INTERVAL};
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
fn golden_furnace_entity_matches_cpp() {
    let json = read_golden("client/furnace_entity.json");
    let mut checks = 0usize;

    let gt = case_lines(&json, "tick");
    let mut f = FurnaceEntity {
        lit_time: 0,
        lit_duration: 0,
        tick_count: 0,
        fuel_count: 3,
    };
    for (i, line) in gt.iter().enumerate().take(3) {
        let (changed, was_lit, lit_time) = f.tick(true, 100);
        assert_eq!(
            sfield(line, "args"),
            format!(
                "{}:{}:{}:{}:{}",
                changed as i32, was_lit as i32, lit_time, f.tick_count, f.fuel_count
            ),
            "tick {i}"
        );
        checks += 1;
    }

    let gn = case_lines(&json, "no_burn");
    let mut f = FurnaceEntity {
        lit_time: 0,
        lit_duration: 0,
        tick_count: 0,
        fuel_count: 1,
    };
    let (changed, _, lit_time) = f.tick(false, 0);
    assert_eq!(
        sfield(gn[0], "args"),
        format!("{}:{}:{}", changed as i32, lit_time, f.tick_count),
        "no_burn"
    );
    checks += 1;

    assert_eq!(BURN_INTERVAL, 200);
    checks += 1;

    let gb = case_lines(&json, "burn_interval");
    let mut f2 = FurnaceEntity {
        lit_time: 300,
        lit_duration: 0,
        tick_count: 0,
        fuel_count: 10,
    };
    let (mut changed, _, mut lit_time) = (false, false, 0);
    for _ in 0..200 {
        let res = f2.tick(true, 0);
        changed = res.0;
        lit_time = res.2;
    }
    assert_eq!(
        sfield(gb[0], "args"),
        format!("{}:{}:{}", changed as i32, lit_time, f2.tick_count),
        "burn_interval"
    );
    checks += 1;

    let gr = case_lines(&json, "tick_reset");
    let mut f3 = FurnaceEntity {
        lit_time: 0,
        lit_duration: 0,
        tick_count: 5,
        fuel_count: 1,
    };
    f3.tick(false, 0);
    assert_eq!(
        sfield(gr[0], "args"),
        format!("{}:{}", f3.lit_time, f3.tick_count),
        "tick_reset"
    );
    checks += 1;

    assert!(checks >= 5, "检查点过少: {checks}");
}
