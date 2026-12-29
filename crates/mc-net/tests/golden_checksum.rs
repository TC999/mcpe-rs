//! RakNet CheckSum 对拍（PORT-NET-012，L0）：golden 由真实 `raknet/CheckSum.cpp` 生成。

use mc_net::raknet::checksum::CheckSum;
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

fn unhex(h: &str) -> Vec<u8> {
    assert!(h.len() % 2 == 0);
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).expect("hex"))
        .collect()
}

fn run_program(prog: &str) -> CheckSum {
    let mut c = CheckSum::new();
    for tok in prog.split(';') {
        if tok.is_empty() {
            continue;
        }
        if tok == "e" {
            c.clear();
        } else if let Some(v) = tok.strip_prefix("b:") {
            c.add_u8(u8::from_str_radix(v, 16).expect("byte"));
        } else if let Some(v) = tok.strip_prefix("w:") {
            c.add_u16(u16::from_str_radix(v, 16).expect("word"));
        } else if let Some(v) = tok.strip_prefix("d:") {
            c.add_u32(u32::from_str_radix(v, 16).expect("dword"));
        } else if let Some(v) = tok.strip_prefix("s:") {
            let bytes = unhex(v);
            c.add_bytes(&bytes);
        } else {
            panic!("未知 token: {tok}");
        }
    }
    c
}

#[test]
fn golden_checksum_matches_cpp() {
    let json = read_golden("net/checksum_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|sum");
        let sum = run_program(prog).get();
        assert_eq!(format!("{sum:08x}"), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 10, "golden checksum 用例数");
}
