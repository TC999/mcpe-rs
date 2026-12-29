//! RakPeer ban list 对拍（PORT-NET-023，L0）。

use mc_net::raknet::ban_list::BanList;
use std::path::PathBuf;

fn read_golden(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests/golden")
        .join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()))
}

fn sfield<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": \"");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {line}"))
        + pat.len();
    let rest = &line[start..];
    let end = rest.find('"').expect("字段无终止引号");
    &rest[..end]
}

fn state(list: &BanList) -> String {
    let items: Vec<String> = list
        .entries()
        .iter()
        .map(|e| format!("{}@{}", e.ip, e.timeout))
        .collect();
    format!("{}=[{}]", list.len(), items.join(","))
}

fn eval(prog: &str) -> String {
    let mut list = BanList::new();
    let mut outs: Vec<String> = Vec::new();
    for tok in prog.split(';') {
        if tok.is_empty() {
            continue;
        }
        let (op, argstr) = match tok.split_once(':') {
            Some((o, a)) => (o, a),
            None => (tok, ""),
        };
        match op {
            "a" => {
                let p: Vec<&str> = argstr.split(',').collect();
                assert_eq!(p.len(), 3, "a args: {argstr}");
                list.add(
                    p[0],
                    p[1].parse::<u32>().expect("ms"),
                    p[2].parse::<u32>().expect("now"),
                );
            }
            "rm" => list.remove(argstr),
            "cl" => list.clear(),
            "q" => {
                let p: Vec<&str> = argstr.split(',').collect();
                assert_eq!(p.len(), 2, "q args: {argstr}");
                let banned = list.is_banned(p[0], p[1].parse::<u32>().expect("now"));
                outs.push(if banned {
                    "1".to_string()
                } else {
                    "0".to_string()
                });
            }
            "s" => outs.push(state(&list)),
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_ban_list_matches_cpp() {
    let json = read_golden("net/ban_list_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "ban_list");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 8, "golden ban_list 用例数");
}
