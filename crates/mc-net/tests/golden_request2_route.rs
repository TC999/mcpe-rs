//! RakPeer REQUEST_2 服务端路由对拍（PORT-NET-034，L0）。

use mc_net::raknet::connection_state::*;
use mc_net::raknet::offline_handshake::resolve_request_2;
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

fn eval(prog: &str) -> String {
    let mut peer = PeerConnectionState::new(0);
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
            "n" => {
                let n: usize = a[0].parse().expect("count");
                peer = PeerConnectionState::new(n);
                outs.push(n.to_string());
            }
            "myg" => {
                peer.my_guid =
                    PeerGuid::new(a[0].parse().expect("g"), a[1].parse().expect("sysIdx"));
            }
            "slot" => {
                let i: usize = a[0].parse().expect("idx");
                if i < peer.remote_systems.len() {
                    peer.remote_systems[i] = RemoteSystem {
                        system_address: PeerAddress::new(
                            a[1].parse().expect("ip"),
                            a[2].parse().expect("port"),
                            a[3].parse().expect("sysIdx"),
                        ),
                        guid: PeerGuid::new(
                            a[4].parse().expect("guid"),
                            a[5].parse().expect("guidSys"),
                        ),
                        is_active: a[6] != "0",
                        connect_mode: ConnectMode::from_u8(a[7].parse().expect("mode")),
                        ..Default::default()
                    };
                }
            }
            "r2" => {
                let data = unhex(a[0]);
                let sender = SystemAddress {
                    binary_address: a[1].parse().expect("senderIp"),
                    port: a[2].parse().expect("senderPort"),
                };
                match resolve_request_2(&data, &peer, sender, a[3] != "0", a[4] != "0") {
                    Some(res) => outs.push(format!("{},{}", res.outcome, hex(&res.reply))),
                    None => outs.push("NONE".to_string()),
                }
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_request2_route_matches_cpp() {
    let json = read_golden("net/request2_route_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "request2_route");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 7, "golden request2_route 用例数");
}
