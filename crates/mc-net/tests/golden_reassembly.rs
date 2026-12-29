//! RakNet 分片重组对拍（PORT-NET-019，L0）：golden 由复刻的操作程序生成。

use mc_net::raknet::reliability::InternalPacket;
use mc_net::raknet::split::SplitPacketReassembler;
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
    if h.is_empty() {
        return Vec::new();
    }
    assert!(h.len() % 2 == 0);
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).expect("hex"))
        .collect()
}

fn hex(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len() * 2);
    for b in data {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn eval(prog: &str) -> String {
    let mut reasm = SplitPacketReassembler::new();
    let mut outs: Vec<String> = Vec::new();
    for tok in prog.split(';') {
        if tok.is_empty() {
            continue;
        }
        let (op, argstr) = match tok.split_once(':') {
            Some((o, a)) => (o, a),
            None => (tok, ""),
        };
        let a: Vec<&str> = if argstr.is_empty() {
            Vec::new()
        } else {
            argstr.split(',').collect()
        };
        match op {
            "r" => {
                let id: u16 = a[0].parse().expect("id");
                let index: u32 = a[1].parse().expect("index");
                let count: u32 = a[2].parse().expect("count");
                let bits: u32 = a[3].parse().expect("bits");
                let data = if a[4] == "-" { Vec::new() } else { unhex(a[4]) };
                let time: u64 = a[5].parse().expect("time");
                let reliability: u8 = a[6].parse().expect("rel");
                let p = InternalPacket {
                    reliability,
                    data_bit_length: bits,
                    split_packet_count: count,
                    split_packet_id: id,
                    split_packet_index: index,
                    data,
                    ..Default::default()
                };
                reasm.insert_packet(p, time);
            }
            "b" => {
                let id: u16 = a[0].parse().expect("id");
                let time: u64 = a[1].parse().expect("time");
                match reasm.build_packet(id, time) {
                    Some(out) => outs.push(format!(
                        "OK,{},{},{}",
                        out.data_bit_length,
                        hex(&out.data),
                        out.reliability
                    )),
                    None => outs.push("NONE".to_string()),
                }
            }
            "c" => {
                let ids: Vec<String> = reasm
                    .channel_ids()
                    .into_iter()
                    .map(|i| i.to_string())
                    .collect();
                outs.push(format!("{}:{}", reasm.channel_count(), ids.join(",")));
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_reassembly_matches_cpp() {
    let json = read_golden("net/reassembly_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "reasm");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 5, "golden reassembly 用例数");
}
