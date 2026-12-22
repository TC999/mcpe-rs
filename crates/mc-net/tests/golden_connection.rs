//! RakNet 连接管理消息对拍（PORT-NET-014，L0）。

use mc_net::raknet::connection::*;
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

fn cases<'a>(json: &'a str, name: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == name)
        .map(|l| sfield(l, "args"))
        .collect()
}

fn unhex(h: &str) -> Vec<u8> {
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

fn u64_hex(s: &str) -> u64 {
    u64::from_str_radix(s, 16).expect("u64 hex")
}

fn internals_from(s: &str) -> [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS] {
    let items: Vec<&str> = s.split(',').collect();
    assert_eq!(
        items.len(),
        MAXIMUM_NUMBER_OF_INTERNAL_IDS,
        "internals: {s}"
    );
    let mut out = [SystemAddress::default(); MAXIMUM_NUMBER_OF_INTERNAL_IDS];
    for (i, item) in items.iter().enumerate() {
        if *item == "-" {
            continue;
        }
        let (ip, port) = item.split_once(':').expect("ip:port");
        out[i] = SystemAddress {
            binary_address: u32::from_str_radix(ip, 16).expect("ip"),
            port: port.parse().expect("port"),
        };
    }
    out
}

fn internals_to(addrs: &[SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS]) -> String {
    addrs
        .iter()
        .map(|a| {
            if a.binary_address == 0 && a.port == 0 {
                "-".to_string()
            } else {
                format!("{:08x}:{}", a.binary_address, a.port)
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn golden_connection_request() {
    let json = read_golden("net/connection_cases.json");
    for args in cases(&json, "conn_request") {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 5);
        let guid = u64_hex(p[0]);
        let ts = u64_hex(p[1]);
        let pw = if p[2] == "-" { Vec::new() } else { unhex(p[2]) };
        let bytes = build_connection_request(guid, ts, &pw);
        assert_eq!(hex(&bytes), p[3], "bytes: {args}");
        assert_eq!((bytes.len() * 8).to_string(), p[4], "bits");
    }
    assert_eq!(cases(&json, "conn_request").len(), 3);
}

#[test]
fn golden_connection_request_parse() {
    let json = read_golden("net/connection_cases.json");
    let list = cases(&json, "conn_request_parse");
    assert_eq!(list.len(), 1);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 5);
        let r = parse_connection_request(&unhex(p[0])).expect("parse");
        assert_eq!(format!("{:016x}", r.guid), p[1]);
        assert_eq!(format!("{:016x}", r.incoming_timestamp), p[2]);
        assert_eq!(u8::from(r.do_security).to_string(), p[3]);
        if p[4] == "-" {
            assert!(r.password.is_empty());
        } else {
            assert_eq!(hex(&r.password), p[4]);
        }
    }
}

#[test]
fn golden_connection_request_accepted() {
    let json = read_golden("net/connection_cases.json");
    let list = cases(&json, "accepted_build");
    assert_eq!(list.len(), 1);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 8);
        let peer = SystemAddress {
            binary_address: u32::from_str_radix(p[0], 16).expect("ip"),
            port: p[1].parse().expect("port"),
        };
        let sysindex: u16 = p[2].parse().expect("sysindex");
        let internals = internals_from(p[3]);
        let bytes = build_connection_request_accepted(
            peer,
            sysindex,
            &internals,
            u64_hex(p[4]),
            u64_hex(p[5]),
        );
        assert_eq!(hex(&bytes), p[6], "bytes: {args}");
        assert_eq!((bytes.len() * 8).to_string(), p[7], "bits");
    }
    let list = cases(&json, "accepted_parse");
    assert_eq!(list.len(), 1);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 7);
        let r = parse_connection_request_accepted(&unhex(p[0])).expect("parse");
        assert_eq!(format!("{:08x}", r.external_address.binary_address), p[1]);
        assert_eq!(r.external_address.port.to_string(), p[2]);
        assert_eq!(r.system_index.to_string(), p[3]);
        assert_eq!(internals_to(&r.internal_ids), p[4]);
        assert_eq!(format!("{:016x}", r.send_ping_time), p[5]);
        assert_eq!(format!("{:016x}", r.send_pong_time), p[6]);
    }
}

#[test]
fn golden_new_incoming_connection() {
    let json = read_golden("net/connection_cases.json");
    let list = cases(&json, "new_incoming_build");
    assert_eq!(list.len(), 1);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 7);
        let peer = SystemAddress {
            binary_address: u32::from_str_radix(p[0], 16).expect("ip"),
            port: p[1].parse().expect("port"),
        };
        let internals = internals_from(p[2]);
        let bytes = build_new_incoming_connection(peer, &internals, u64_hex(p[3]), u64_hex(p[4]));
        assert_eq!(hex(&bytes), p[5], "bytes: {args}");
        assert_eq!((bytes.len() * 8).to_string(), p[6], "bits");
    }
    let list = cases(&json, "new_incoming_parse");
    assert_eq!(list.len(), 1);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 6);
        let r = parse_new_incoming_connection(&unhex(p[0])).expect("parse");
        assert_eq!(format!("{:08x}", r.address.binary_address), p[1]);
        assert_eq!(r.address.port.to_string(), p[2]);
        assert_eq!(internals_to(&r.internal_ids), p[3]);
        assert_eq!(format!("{:016x}", r.send_ping_time), p[4]);
        assert_eq!(format!("{:016x}", r.send_pong_time), p[5]);
    }
}

#[test]
fn golden_disconnection_ping_pong_invalid_password() {
    let json = read_golden("net/connection_cases.json");

    for args in cases(&json, "disconnect_notify") {
        let p: Vec<&str> = args.split('|').collect();
        let bytes = build_disconnection_notification();
        assert_eq!(hex(&bytes), p[0]);
        assert_eq!((bytes.len() * 8).to_string(), p[1]);
    }

    for args in cases(&json, "conn_ping") {
        let p: Vec<&str> = args.split('|').collect();
        let time = u64_hex(p[0]);
        let bytes = build_connected_ping(time);
        assert_eq!(hex(&bytes), p[1]);
        assert_eq!((bytes.len() * 8).to_string(), p[2]);
        assert_eq!(parse_connected_ping(&bytes), Some(time));
    }

    for args in cases(&json, "conn_pong") {
        let p: Vec<&str> = args.split('|').collect();
        let ping = u64_hex(p[0]);
        let now = u64_hex(p[1]);
        let bytes = build_connected_pong(ping, now);
        assert_eq!(hex(&bytes), p[2]);
        assert_eq!((bytes.len() * 8).to_string(), p[3]);
        assert_eq!(parse_connected_pong(&bytes), Some((ping, now)));
    }

    for args in cases(&json, "invalid_password") {
        let p: Vec<&str> = args.split('|').collect();
        let guid = u64_hex(p[0]);
        let bytes = build_invalid_password(guid);
        assert_eq!(hex(&bytes), p[1]);
        assert_eq!((bytes.len() * 8).to_string(), p[2]);
        assert_eq!(parse_invalid_password(&bytes), Some(guid));
    }
}
