//! RakNet offline 握手对拍（PORT-NET-013，L0）：request1/reply1/build_request2/
//! request2_reply/reply2_parse/error_guid。

use mc_net::raknet::offline_handshake::*;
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

fn cases<'a>(json: &'a str, name: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == name)
        .map(|l| sfield(l, "args"))
        .collect()
}

fn u64_hex(s: &str) -> u64 {
    u64::from_str_radix(s, 16).expect("u64 hex")
}

fn check_bits(bits: &str, data: &[u8]) {
    let bits_n: usize = bits.parse().expect("bits");
    if bits_n % 8 == 0 {
        assert_eq!(bits_n, data.len() * 8, "字节对齐包位数应等于 字节数*8");
    } else {
        assert_eq!(
            bits_n.div_ceil(8),
            data.len(),
            "非对齐包位数与字节数应满足 ceil(bits/8)"
        );
    }
}

#[test]
fn golden_handshake_request1() {
    let json = read_golden("net/handshake_cases.json");
    let list = cases(&json, "request1");
    assert_eq!(list.len(), 5);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 4, "request1 args: {args}");
        let req = unhex(p[0]);
        let guid = u64_hex(p[1]);
        let got = handle_open_connection_request_1(&req, guid);
        if p[2] == "-" {
            assert!(got.is_none(), "应无应答: {args}");
            assert_eq!(p[3], "-");
        } else {
            let reply = got.unwrap_or_else(|| panic!("应有应答: {args}"));
            assert_eq!(hex(&reply), p[2], "reply hex: {args}");
            check_bits(p[3], &reply);
        }
    }
}

#[test]
fn golden_handshake_reply1_parse() {
    let json = read_golden("net/handshake_cases.json");
    let list = cases(&json, "reply1_parse");
    assert_eq!(list.len(), 2);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 5);
        let data = unhex(p[0]);
        let r = parse_reply_1(&data).unwrap_or_else(|| panic!("parse: {args}"));
        assert_eq!(format!("{:016x}", r.server_guid), p[1]);
        assert_eq!(u8::from(r.server_has_security).to_string(), p[2]);
        match &r.cookie {
            Some(c) => assert_eq!(format!("{c:08x}"), p[3]),
            None => assert_eq!(p[3], "-"),
        }
        assert_eq!(r.mtu.to_string(), p[4]);
    }
}

#[test]
fn golden_handshake_build_request2() {
    let json = read_golden("net/handshake_cases.json");
    let list = cases(&json, "build_request2");
    assert_eq!(list.len(), 2);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 6);
        let reply1 = parse_reply_1(&unhex(p[0])).expect("reply1");
        let addr = SystemAddress {
            binary_address: u32::from_str_radix(p[1], 16).expect("ip"),
            port: p[2].parse().expect("port"),
        };
        let cg = u64_hex(p[3]);
        let req = build_request_2(&reply1, addr, cg);
        assert_eq!(hex(&req), p[4], "request2 hex: {args}");
        check_bits(p[5], &req);
    }
}

#[test]
fn golden_handshake_request2_reply() {
    let json = read_golden("net/handshake_cases.json");
    let list = cases(&json, "request2_reply");
    assert_eq!(list.len(), 5);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 9);
        let req = parse_request_2(&unhex(p[0])).unwrap_or_else(|| panic!("req2 parse: {args}"));
        let sender = SystemAddress {
            binary_address: u32::from_str_radix(p[1], 16).expect("ip"),
            port: p[2].parse().expect("port"),
        };
        let server_guid = u64_hex(p[3]);
        let allow = p[4] == "1";
        let outcome = match p[5] {
            "0" => Request2Outcome::Allow,
            "1" => Request2Outcome::DuplicateRequest,
            "2" => Request2Outcome::AlreadyConnected,
            other => panic!("outcome: {other}"),
        };
        let recent = p[6] == "1";
        let reply =
            handle_open_connection_request_2(&req, sender, server_guid, allow, outcome, recent);
        assert_eq!(hex(&reply), p[7], "reply hex: {args}");
        check_bits(p[8], &reply);
    }
}

#[test]
fn golden_handshake_reply2_parse() {
    let json = read_golden("net/handshake_cases.json");
    let list = cases(&json, "reply2_parse");
    assert_eq!(list.len(), 2);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 6);
        let r = parse_reply_2(&unhex(p[0])).unwrap_or_else(|| panic!("reply2 parse: {args}"));
        assert_eq!(format!("{:016x}", r.guid), p[1]);
        assert_eq!(format!("{:08x}", r.binding_address.binary_address), p[2]);
        assert_eq!(r.binding_address.port.to_string(), p[3]);
        assert_eq!(r.mtu.to_string(), p[4]);
        assert_eq!(u8::from(r.do_security).to_string(), p[5]);
    }
}

#[test]
fn golden_handshake_error_guid() {
    let json = read_golden("net/handshake_cases.json");
    let list = cases(&json, "error_guid");
    assert_eq!(list.len(), 4);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 2);
        let got = error_packet_guid(&unhex(p[0]));
        match (p[1], got) {
            ("-", None) => {}
            (guid_hex, Some(g)) => assert_eq!(format!("{g:016x}"), guid_hex, "error guid: {args}"),
            _ => panic!("error_guid 不匹配: {args}"),
        }
    }
}
