//! RakPeer guid/address 查询与远程系统查找对拍（PORT-NET-033，L0）。

use mc_net::raknet::connection_state::*;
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

fn guid_str(g: PeerGuid) -> String {
    if g.g == u64::MAX {
        "U-".to_string()
    } else {
        format!("{}:{}", g.g, g.system_index)
    }
}

fn addr_str(a: PeerAddress) -> String {
    if a == PeerAddress::unassigned() {
        "U-".to_string()
    } else {
        format!("{}:{}", a.binary_address, a.port)
    }
}

fn eval(prog: &str) -> String {
    let mut st = PeerConnectionState::new(0);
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
        let parse_addr = |ip: &str, port: &str, sys_idx: &str| -> PeerAddress {
            let ip: u32 = ip.parse().expect("ip");
            let port: u16 = port.parse().expect("port");
            if ip == 0 && port == 0 {
                PeerAddress::unassigned()
            } else {
                PeerAddress::new(ip, port, sys_idx.parse().expect("sysIdx"))
            }
        };
        match op {
            "n" => {
                let n: usize = a[0].parse().expect("count");
                st = PeerConnectionState::new(n);
                outs.push(n.to_string());
            }
            "myg" => {
                st.my_guid = PeerGuid::new(a[0].parse().expect("g"), a[1].parse().expect("sysIdx"));
            }
            "int" => {
                st.internal_id = PeerAddress::new(
                    a[0].parse().expect("ip"),
                    a[1].parse().expect("port"),
                    a[2].parse().expect("sysIdx"),
                );
            }
            "slot" => {
                let i: usize = a[0].parse().expect("idx");
                if i < st.remote_systems.len() {
                    st.remote_systems[i] = RemoteSystem {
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
            "gfa" => {
                let input = parse_addr(a[0], a[1], a[2]);
                outs.push(guid_str(st.get_guid_from_system_address(input)));
            }
            "sfig" => {
                let g = PeerGuid::new(a[0].parse().expect("g"), a[1].parse().expect("sysIdx"));
                outs.push(
                    st.get_system_index_from_guid(g)
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                );
            }
            "safg" => {
                let g = PeerGuid::new(a[0].parse().expect("g"), a[1].parse().expect("sysIdx"));
                outs.push(addr_str(st.get_system_address_from_guid(g)));
            }
            "rsa" => {
                let sa = parse_addr(a[0], a[1], a[2]);
                let idx = st.get_remote_system_from_system_address(sa, a[3] != "0", a[4] != "0");
                outs.push(
                    idx.map(|v| v.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                );
            }
            "rg" => {
                let g = PeerGuid::new(a[0].parse().expect("g"), a[1].parse().expect("sysIdx"));
                let idx = st.get_remote_system_from_guid(g, a[2] != "0");
                outs.push(
                    idx.map(|v| v.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                );
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_peer_lookup_matches_cpp() {
    let json = read_golden("net/peer_lookup_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "peer_lookup");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 5, "golden peer_lookup 用例数");
}
