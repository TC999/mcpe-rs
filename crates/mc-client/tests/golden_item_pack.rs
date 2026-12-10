//! 物品包对拍（PORT-CLIENT-035，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_item_pack_cases()）。

use mc_client::item_pack::{is_any_aux_value, ItemPack};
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

fn pack(pairs: &[(i32, i32)]) -> ItemPack {
    let mut p = ItemPack::default();
    for (id, c) in pairs {
        p.add(*id, *c);
    }
    p
}

#[test]
fn golden_item_pack_matches_cpp() {
    let json = read_golden("client/item_pack.json");
    let mut checks = 0usize;

    // add / getCount
    let ga = case_lines(&json, "add");
    let mut p = ItemPack::default();
    for id in [10, 20, 10, -5, 10, 0] {
        p.add(id, 1);
    }
    let mut s = String::new();
    for (id, c) in p.get_item_instances() {
        s.push_str(&format!("{id}@{c},"));
    }
    s.push_str(&format!(
        "|c10={},c20={},c-5={}",
        p.get_count(10),
        p.get_count(20),
        p.get_count(-5)
    ));
    assert_eq!(sfield(ga[0], "args"), s, "add");
    checks += 1;

    // getMaxMultipliesOf
    let gm = case_lines(&json, "mult");
    type Pairs = [(i32, i32)];
    let cases: [(&Pairs, &Pairs); 7] = [
        (&[(10, 5)], &[(10, 2)]),
        (&[(10, 5)], &[]),
        (&[(10, 5)], &[(20, 1)]),
        (&[(10, 5)], &[(10, 0)]),
        (&[(10, 200), (20, 50)], &[(10, 1), (20, 1)]),
        (&[(10, 1000)], &[(10, 1)]),
        (&[], &[(0, 5)]),
    ];
    for (i, (mine, need)) in cases.iter().enumerate() {
        let mp = pack(mine);
        let np = pack(need);
        assert_eq!(
            sfield(gm[i], "args"),
            mp.get_max_multiplies_of(&np).to_string(),
            "mult {i}"
        );
        checks += 1;
    }

    // id 编码
    let ge = case_lines(&json, "encode");
    for (i, id) in [1, 24, 35, 44, 255, 256].iter().enumerate() {
        let got = format!(
            "{}:{}",
            ItemPack::id_for_item_instance(*id, 3),
            ItemPack::id_for_item_instance_any_aux(*id)
        );
        assert_eq!(sfield(ge[i], "args"), got, "encode {i}");
        checks += 1;
    }
    assert!(is_any_aux_value(1));
    assert!(!is_any_aux_value(24));
    assert!(!is_any_aux_value(35));
    assert!(!is_any_aux_value(44));
    assert!(!is_any_aux_value(300));

    // 解码
    let gd = case_lines(&json, "decode");
    for (i, id) in [0, 1, 511, 512 * 5 + 7].iter().enumerate() {
        let (item, aux) = ItemPack::item_instance_for_id(*id);
        assert_eq!(sfield(gd[i], "args"), format!("{item}:{aux}"), "decode {i}");
        checks += 1;
    }

    assert!(checks >= 17, "检查点过少: {checks}");
}
