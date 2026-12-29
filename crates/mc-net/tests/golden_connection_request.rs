//! RakPeer CONNECTION_REQUEST 解析与应答对拍（PORT-NET-036，L0）。

use mc_net::raknet::connection_request::*;
use mc_net::raknet::connection_state::ConnectMode;
use mc_net::raknet_instance::SystemAddress;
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

fn unassigned_list() -> [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS] {
    [SystemAddress {
        binary_address: 0,
        port: 0,
    }; MAXIMUM_NUMBER_OF_INTERNAL_IDS]
}

fn eval(prog: &str) -> String {
    let mut my_guid = 0u64;
    let mut sys = SystemAddress {
        binary_address: 0,
        port: 0,
    };
    let mut sys_index = 0u16;
    let mut now = 0u64;
    let mut ip_list = unassigned_list();
    let mut outs: Vec<String> = Vec::new();
    for tok in prog.split(';') {
        if tok.is_empty() {
            continue;
        }
        let (op, argstr) = match tok.split_once(':') {
            Some((o, x)) => (o, x),
            None => (tok, ""),
        };
        let a: Vec<&str> = if argstr.is_empty() {
            Vec::new()
        } else {
            argstr.split(',').collect()
        };
        match op {
            "cfg" => {
                my_guid = a[0].parse().expect("myGuid");
                sys = SystemAddress {
                    binary_address: a[1].parse().expect("sysIp"),
                    port: a[2].parse().expect("sysPort"),
                };
                sys_index = a[3].parse().expect("sysIndex");
                now = a[4].parse().expect("now");
                ip_list = unassigned_list();
            }
            "ipl" => {
                let i: usize = a[0].parse().expect("idx");
                if i < MAXIMUM_NUMBER_OF_INTERNAL_IDS {
                    ip_list[i] = SystemAddress {
                        binary_address: a[1].parse().expect("ip"),
                        port: a[2].parse().expect("port"),
                    };
                }
            }
            "cr" => {
                let data = unhex(a[0]);
                let pass = if a[1] == "-" { Vec::new() } else { unhex(a[1]) };
                match parse_connection_request_packet(
                    &data, &pass, my_guid, sys, sys_index, &ip_list, now,
                ) {
                    Some(r) => {
                        let mode = match r.new_connect_mode {
                            ConnectMode::DisconnectAsapSilently => 2,
                            ConnectMode::HandlingConnectionRequest => 5,
                            other => other as u8,
                        };
                        outs.push(format!(
                            "{},{},{}",
                            u8::from(r.invalid_password),
                            mode,
                            hex(&r.reply)
                        ));
                    }
                    None => outs.push("NONE".to_string()),
                }
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_connection_request_matches_cpp() {
    let json = read_golden("net/connection_request_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "connection_request");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 6, "golden connection_request 用例数");
}
