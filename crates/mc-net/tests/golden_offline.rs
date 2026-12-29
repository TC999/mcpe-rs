//! RakNet 离线消息对拍（PORT-NET-012，L0）：detect / ping_pong / pong_deliver。

use mc_net::raknet::offline::{
    is_offline_message, unconnected_ping_response, unconnected_pong_delivery,
};
use mc_net::raknet_instance::message_id;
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

#[test]
fn golden_offline_detect() {
    let json = read_golden("net/offline_cases.json");
    let list = cases(&json, "detect");
    assert_eq!(list.len(), 13);
    for args in list {
        let (data_hex, expect) = args.split_once('|').expect("detect args");
        let got = is_offline_message(&unhex(data_hex));
        assert_eq!(if got { "1" } else { "0" }, expect, "detect:{data_hex}");
    }
}

#[test]
fn golden_offline_ping_pong() {
    let json = read_golden("net/offline_cases.json");
    let list = cases(&json, "ping_pong");
    assert_eq!(list.len(), 3);
    for args in &list {
        let parts: Vec<&str> = args.split('|').collect();
        assert_eq!(parts.len(), 6, "ping_pong args: {args}");
        let req = unhex(parts[0]);
        let my_guid = u64::from_str_radix(parts[1], 16).expect("guid");
        let allow = parts[2] == "1";
        let resp = unhex(parts[3]);
        let got = unconnected_ping_response(&req, my_guid, &resp, allow);
        match (parts[4], got) {
            ("-", None) => {}
            (expect_pong, Some(p)) => {
                assert_eq!(hex(&p.pong), expect_pong, "pong bytes: {args}");
                assert_eq!(p.delivered_id.to_string(), parts[5], "delivered id");
            }
            (expect_pong, None) => panic!("期望 pong {expect_pong} 但得到 None: {args}"),
        }
    }
    // 首例：ID_UNCONNECTED_PING（id 1）必定响应；第二例 OPEN_CONNECTIONS + allow=false 不响应
    let first: Vec<&str> = list[0].split('|').collect();
    assert_eq!(int_id_of(&unhex(first[0])), message_id::ID_UNCONNECTED_PING);
    let second: Vec<&str> = list[1].split('|').collect();
    assert_eq!(
        int_id_of(&unhex(second[0])),
        message_id::ID_UNCONNECTED_PING_OPEN_CONNECTIONS
    );
    assert_eq!(second[2], "0");
    assert_eq!(second[4], "-");
    assert_eq!(second[5], "-");
}

fn int_id_of(data: &[u8]) -> u8 {
    data[0]
}

#[test]
fn golden_offline_pong_deliver() {
    let json = read_golden("net/offline_cases.json");
    let list = cases(&json, "pong_deliver");
    assert_eq!(list.len(), 2);
    for args in list {
        let parts: Vec<&str> = args.split('|').collect();
        assert_eq!(parts.len(), 3, "pong_deliver args: {args}");
        let pong = unhex(parts[0]);
        let got = unconnected_pong_delivery(&pong);
        match (parts[1], parts[2], got) {
            ("-", "-", None) => {}
            (guid_hex, data_hex, Some(d)) => {
                assert_eq!(format!("{:016x}", d.guid), guid_hex, "guid: {args}");
                assert_eq!(hex(&d.data), data_hex, "delivered data: {args}");
            }
            _ => panic!("pong_deliver 不匹配: {args}"),
        }
    }
}
