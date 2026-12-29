//! RakNet 分片与有序判定对拍（PORT-NET-018，L0）。

use mc_net::raknet::reliability::InternalPacket;
use mc_net::raknet::split::*;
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
    if h.is_empty() {
        return Vec::new();
    }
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

#[test]
fn golden_split_older_ordered() {
    let json = read_golden("net/split_cases.json");
    let list = cases(&json, "older");
    assert_eq!(list.len(), 10);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 3);
        let new_idx: u32 = p[0].parse().expect("new");
        let waiting: u32 = p[1].parse().expect("waiting");
        let got = is_older_ordered_packet(new_idx, waiting);
        assert_eq!(if got { "1" } else { "0" }, p[2], "older: {args}");
    }
}

#[test]
fn golden_split_packets() {
    let json = read_golden("net/split_cases.json");
    let list = cases(&json, "split");
    assert_eq!(list.len(), 8);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        let is_fail = p.len() == 6 && p[5] == "FAIL";
        assert!(
            is_fail || p.len() == 8,
            "split args: {args} (len {})",
            p.len()
        );
        let reliability: u8 = p[0].parse().expect("rel");
        let data_bits: u32 = p[1].parse().expect("bits");
        let data = unhex(p[2]);
        let mtu: u32 = p[3].parse().expect("mtu");
        let split_id = u16::from_str_radix(p[4], 16).expect("split id");
        let packet = InternalPacket {
            reliability,
            data_bit_length: data_bits,
            data,
            ..Default::default()
        };
        let got = split_packet(&packet, mtu, split_id);
        if is_fail {
            assert!(got.is_none(), "应失败: {args}");
            continue;
        }
        let result = got.unwrap_or_else(|| panic!("应成功: {args}"));
        assert_eq!(result.chunks.len().to_string(), p[5], "count: {args}");
        assert_eq!(
            format!("{:04x}", result.next_split_packet_id),
            p[6],
            "next id: {args}"
        );
        let expect_chunks: Vec<&str> = if p[7].is_empty() {
            Vec::new()
        } else {
            p[7].split(';').collect()
        };
        assert_eq!(result.chunks.len(), expect_chunks.len(), "chunk count");
        for (c, e) in result.chunks.iter().zip(expect_chunks.iter()) {
            let f: Vec<&str> = e.split(',').collect();
            assert_eq!(f.len(), 5, "chunk format: {e}");
            assert_eq!(c.data_bit_length.to_string(), f[0], "chunk bits: {args}");
            assert_eq!(c.split_packet_index.to_string(), f[1], "chunk index");
            assert_eq!(format!("{:04x}", c.split_packet_id), f[2], "chunk id");
            assert_eq!(c.split_packet_count.to_string(), f[3], "chunk count field");
            assert_eq!(hex(&c.data), f[4], "chunk data: {args}");
        }
    }
}

#[test]
fn golden_split_upgrade() {
    let json = read_golden("net/split_cases.json");
    let list = cases(&json, "upgrade");
    assert_eq!(list.len(), 8);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        let input: u8 = p[0].parse().expect("in");
        assert_eq!(
            split_reliability_upgrade(input).to_string(),
            p[1],
            "upgrade: {args}"
        );
    }
}

#[test]
fn golden_split_needs_and_mtu() {
    let json = read_golden("net/split_cases.json");

    let list = cases(&json, "needs_split");
    assert_eq!(list.len(), 5);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        let bits: u32 = p[0].parse().expect("bits");
        let mtu: u32 = p[1].parse().expect("mtu");
        assert_eq!(
            if needs_split(bits, mtu) { "1" } else { "0" },
            p[2],
            "needs_split: {args}"
        );
    }

    let list = cases(&json, "mtu");
    assert_eq!(list.len(), 3);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        let mtu: u32 = p[0].parse().expect("mtu");
        assert_eq!(
            max_datagram_size_excluding_message_header_bytes(mtu).to_string(),
            p[1]
        );
        assert_eq!(
            max_datagram_size_excluding_message_header_bits(mtu).to_string(),
            p[2]
        );
        assert_eq!(max_data_size_bytes(mtu).to_string(), p[3]);
    }
}
