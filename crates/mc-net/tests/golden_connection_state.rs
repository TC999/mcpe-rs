//! RakPeer 连接状态查询/取消对拍（PORT-NET-031，L0）。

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

fn addr_from(ip: &str, port: &str, sys_idx: &str) -> PeerAddress {
    let ip: u32 = ip.parse().expect("ip");
    let port: u16 = port.parse().expect("port");
    if ip == 0 && port == 0 {
        PeerAddress::unassigned()
    } else {
        PeerAddress::new(ip, port, sys_idx.parse().expect("sysIdx"))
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
        match op {
            "n" => {
                let n: usize = a[0].parse().expect("count");
                st = PeerConnectionState::new(n);
                outs.push(n.to_string());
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
            "rq" => {
                let ip: u32 = a[0].parse().expect("ip");
                let port: u16 = a[1].parse().expect("port");
                st.requested_connection_queue
                    .push(PeerAddress::new(ip, port, SYSTEM_INDEX_NONE));
            }
            "gc" => {
                let sa = addr_from(a[0], a[1], a[2]);
                let guid =
                    PeerGuid::new(a[3].parse().expect("guid"), a[4].parse().expect("guidSys"));
                let aog = if sa == PeerAddress::unassigned() {
                    AddressOrGuid::from_guid(guid)
                } else {
                    AddressOrGuid {
                        system_address: sa,
                        rak_net_guid: guid,
                    }
                };
                let state = st.get_connection_state(aog);
                let code = match state {
                    ConnectionState::Pending => 0,
                    ConnectionState::Connecting => 1,
                    ConnectionState::Connected => 2,
                    ConnectionState::Disconnecting => 3,
                    ConnectionState::SilentlyDisconnecting => 4,
                    ConnectionState::Disconnected => 5,
                    ConnectionState::NotConnected => 6,
                };
                outs.push(code.to_string());
            }
            "ga" => {
                let sa = addr_from(a[0], a[1], a[2]);
                let idx = st.get_index_from_system_address(sa, a[3] != "0");
                outs.push(
                    idx.map(|v| v.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                );
            }
            "gg" => {
                let guid =
                    PeerGuid::new(a[0].parse().expect("guid"), a[1].parse().expect("guidSys"));
                let idx = st.get_index_from_guid(guid);
                outs.push(
                    idx.map(|v| v.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                );
            }
            "sa" => {
                let index: i32 = a[0].parse().expect("index");
                let sa = st.get_system_address_from_index(index);
                if sa == PeerAddress::unassigned() {
                    outs.push("U-".to_string());
                } else {
                    outs.push(format!("{}:{}", sa.binary_address, sa.port));
                }
            }
            "gi" => {
                let index: i32 = a[0].parse().expect("index");
                let g = st.get_guid_from_index(index);
                if g.g == u64::MAX {
                    outs.push("U-".to_string());
                } else {
                    outs.push(g.g.to_string());
                }
            }
            "ca" => {
                let target = PeerAddress::new(
                    a[0].parse().expect("ip"),
                    a[1].parse().expect("port"),
                    SYSTEM_INDEX_NONE,
                );
                st.cancel_connection_attempt(target);
                let items: Vec<String> = st
                    .requested_connection_queue
                    .iter()
                    .map(|x| format!("{}:{}", x.binary_address, x.port))
                    .collect();
                outs.push(format!(
                    "{}=[{}]",
                    st.requested_connection_queue.len(),
                    items.join(",")
                ));
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_connection_state_matches_cpp() {
    let json = read_golden("net/connection_state_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "conn_state");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 7, "golden connection_state 用例数");
}
