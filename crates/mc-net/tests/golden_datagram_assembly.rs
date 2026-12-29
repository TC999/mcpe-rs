//! RakNet datagram 组包记账对拍（PORT-NET-026，L0）。

use mc_net::raknet::datagram_assembly::*;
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

fn join_u(v: &[u32]) -> String {
    if v.is_empty() {
        "-".to_string()
    } else {
        v.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join("/")
    }
}

fn join_b(v: &[bool]) -> String {
    if v.is_empty() {
        "-".to_string()
    } else {
        v.iter().map(|b| if *b { '1' } else { '0' }).collect()
    }
}

fn state(a: &DatagramAssembly) -> String {
    format!(
        "dsf={};adsf={};n={};b={};p={};s={};d={}",
        a.datagram_size_so_far(),
        a.all_datagram_sizes_so_far(),
        a.packets().len(),
        join_u(a.boundaries()),
        join_b(a.is_pair()),
        join_u(a.sizes_in_bytes()),
        join_b(a.to_dealloc())
    )
}

fn eval(prog: &str) -> String {
    let mut a = DatagramAssembly::new();
    let mut outs: Vec<String> = Vec::new();
    for tok in prog.split(';') {
        if tok.is_empty() {
            continue;
        }
        let (op, argstr) = match tok.split_once(':') {
            Some((o, x)) => (o, x),
            None => (tok, ""),
        };
        let ar: Vec<&str> = if argstr.is_empty() {
            Vec::new()
        } else {
            argstr.split(',').collect()
        };
        match op {
            "p" => {
                let data_bits: u32 = ar[0].parse().expect("dataBits");
                let header_bits: u32 = ar[1].parse().expect("headerBits");
                a.push_packet(
                    AssembledPacket {
                        data_bit_length: data_bits,
                        header_length: header_bits,
                    },
                    ar[2] != "0",
                );
            }
            "d" => a.push_datagram(),
            "t" => outs.push(if a.tag_most_recent_push_as_second_of_packet_pair() {
                "1".to_string()
            } else {
                "0".to_string()
            }),
            "r" => a.reset_packets_and_datagrams(),
            "a" => {
                let v: u32 = ar[0].parse().expect("adsf");
                a.set_all_datagram_sizes_so_far(v);
            }
            "at" => {
                let last: u32 = ar[0].parse().expect("last");
                let cur: u64 = ar[1].parse().expect("cur");
                let timeout: u32 = ar[2].parse().expect("timeout");
                outs.push(if ack_timeout(last, cur, timeout) {
                    "1".to_string()
                } else {
                    "0".to_string()
                });
            }
            "s" => outs.push(state(&a)),
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_datagram_assembly_matches_cpp() {
    let json = read_golden("net/datagram_assembly_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "datagram_assembly");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 8, "golden datagram_assembly 用例数");
}
