//! RakPeer ID_CONNECTION_REQUEST_ACCEPTED 分支对拍（PORT-NET-037，L0）。

use mc_net::raknet::connection_accepted::*;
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

fn mode_from(v: u8) -> ConnectMode {
    match v {
        4 => ConnectMode::RequestedConnection,
        5 => ConnectMode::HandlingConnectionRequest,
        7 => ConnectMode::Connected,
        _ => ConnectMode::from_u8(v),
    }
}

fn unassigned_list() -> [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS] {
    [SystemAddress {
        binary_address: 0,
        port: 0,
    }; MAXIMUM_NUMBER_OF_INTERNAL_IDS]
}

fn tracker_state(t: &PingTracker) -> String {
    let items: Vec<String> = t
        .entries
        .iter()
        .map(|e| format!("{}@{}", e.ping_time, e.clock_differential))
        .collect();
    format!("{},{},{}", t.write_index, t.lowest_ping, items.join(";"))
}

fn eval(prog: &str) -> String {
    let mut mode = ConnectMode::from_u8(0);
    let mut allow_mig = false;
    let mut sender = SystemAddress {
        binary_address: 0,
        port: 0,
    };
    let mut now = 0u64;
    let mut ip_list = unassigned_list();
    let mut tracker = PingTracker::default();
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
                mode = mode_from(a[0].parse().expect("mode"));
                allow_mig = a[1] != "0";
                sender = SystemAddress {
                    binary_address: a[2].parse().expect("senderIp"),
                    port: a[3].parse().expect("senderPort"),
                };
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
            "acc" => {
                let data = unhex(a[0]);
                match handle_connection_request_accepted(
                    &data,
                    mode,
                    allow_mig,
                    sender,
                    &ip_list,
                    now,
                    &mut tracker,
                ) {
                    None => outs.push("NONE".to_string()),
                    Some(r) => {
                        if !r.allowed {
                            outs.push(format!("0,{}", u8::from(r.already_connected)));
                        } else {
                            let ping_hex = match &r.ping_packet {
                                Some(p) => hex(p),
                                None => "-".to_string(),
                            };
                            outs.push(format!(
                                "1,{},7,{}:{},{},{},{},{},{}",
                                u8::from(r.already_connected),
                                r.external_id.binary_address,
                                r.external_id.port,
                                r.system_index,
                                r.send_ping_time,
                                r.send_pong_time,
                                hex(&r.new_incoming_connection),
                                ping_hex
                            ));
                        }
                    }
                }
            }
            "pt" => outs.push(tracker_state(&tracker)),
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_connection_accepted_matches_cpp() {
    let json = read_golden("net/connection_accepted_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "connection_accepted");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 7, "golden connection_accepted 用例数");
}
