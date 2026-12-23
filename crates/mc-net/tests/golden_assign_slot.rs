//! RakPeer AssignSystemAddressToRemoteSystemList 对拍（PORT-NET-035，L0）。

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

fn state(st: &PeerConnectionState) -> String {
    let items: Vec<String> = st
        .remote_systems
        .iter()
        .enumerate()
        .map(|(i, rs)| {
            format!(
                "{}:{}:{}:{}:{}:{}:{}:{}",
                i,
                u8::from(rs.is_active),
                rs.system_address.binary_address,
                rs.system_address.port,
                rs.guid.g,
                rs.connect_mode as u8,
                rs.connection_time,
                rs.mtu_size
            )
        })
        .collect();
    format!("{}=[{}]", st.remote_systems.len(), items.join(","))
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
                        connection_time: a[8].parse().expect("ct"),
                        mtu_size: a[9].parse().expect("mtu"),
                        ..Default::default()
                    };
                }
            }
            "as" => {
                let sa = PeerAddress::new(
                    a[0].parse().expect("ip"),
                    a[1].parse().expect("port"),
                    a[2].parse().expect("sysIdx"),
                );
                let guid =
                    PeerGuid::new(a[3].parse().expect("guid"), a[4].parse().expect("guidSys"));
                let mode = ConnectMode::from_u8(a[5].parse().expect("mode"));
                let incoming_mtu: i32 = a[6].parse().expect("inMtu");
                let r = st.assign_system_address_to_remote_system_list(
                    sa,
                    mode,
                    guid,
                    incoming_mtu,
                    a[7] != "0",
                    a[8] != "0",
                    a[9].parse().expect("now"),
                );
                let idx = r
                    .assigned_index
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".to_string());
                outs.push(format!(
                    "{},{}",
                    idx,
                    u8::from(r.this_ip_connected_recently)
                ));
            }
            "s" => outs.push(state(&st)),
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_assign_slot_matches_cpp() {
    let json = read_golden("net/assign_slot_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "assign_slot");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 7, "golden assign_slot 用例数");
}
