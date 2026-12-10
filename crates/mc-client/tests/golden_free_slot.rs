//! 空槽分配对拍（PORT-CLIENT-057，L0）。
use mc_client::free_slot::{add_to_free_slot, get_free_slot};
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

fn mk_arr(vals: &[i32]) -> Vec<Option<i32>> {
    vals.iter()
        .map(|&v| if v < 0 { None } else { Some(v) })
        .collect()
}

#[test]
fn golden_free_slot_matches_cpp() {
    let json = read_golden("client/free_slot.json");
    let mut checks = 0usize;

    let gf = case_lines(&json, "free");
    let items = mk_arr(&[1, 2, 3, -1, 5, -1, 7, -1, 9, -1]);
    assert_eq!(
        sfield(gf[0], "args"),
        get_free_slot(3, &items).to_string(),
        "free 0"
    );
    let items2 = mk_arr(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(
        sfield(gf[1], "args"),
        get_free_slot(3, &items2).to_string(),
        "free 1"
    );
    let items3 = mk_arr(&[1, 2, 3, 4, -1, 6, -1, 8, 9, -1]);
    assert_eq!(
        sfield(gf[2], "args"),
        get_free_slot(3, &items3).to_string(),
        "free 2"
    );
    let items0 = mk_arr(&[-1, -1, -1, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(
        sfield(gf[3], "args"),
        get_free_slot(3, &items0).to_string(),
        "free 3"
    );
    checks += 4;

    let ga = case_lines(&json, "add");
    let mut items4 = mk_arr(&[1, 2, 3, -1, 5, -1, 7, -1, 9, -1]);
    let res = add_to_free_slot(&mut items4, 3, 10, 3);
    assert_eq!(
        sfield(ga[0], "args"),
        format!("{}:{}:{}", res.slot, res.count, res.ok as i32),
        "add"
    );
    checks += 1;

    let gn = case_lines(&json, "add_nofree");
    let mut items5 = mk_arr(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    let res2 = add_to_free_slot(&mut items5, 3, 10, 3);
    assert_eq!(
        sfield(gn[0], "args"),
        format!("{}:{}", res2.slot, res2.count),
        "add_nofree"
    );
    checks += 1;

    assert!(checks >= 6, "检查点过少: {checks}");
}
