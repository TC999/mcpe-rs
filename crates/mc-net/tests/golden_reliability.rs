//! RakNet ReliabilityLayer 消息头对拍（PORT-NET-015，L0）。

use mc_net::bitstream::BitStream;
use mc_net::raknet::reliability::*;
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

fn fields_from(p: &[&str]) -> InternalPacket {
    InternalPacket {
        reliability: p[0].parse().expect("rel"),
        data_bit_length: p[1].parse().expect("bits"),
        reliable_message_number: u32::from_str_radix(p[2], 16).expect("msg"),
        sequencing_index: u32::from_str_radix(p[3], 16).expect("seq"),
        ordering_index: u32::from_str_radix(p[4], 16).expect("ord"),
        ordering_channel: p[5].parse().expect("chan"),
        split_packet_count: p[6].parse().expect("splitCount"),
        split_packet_id: u16::from_str_radix(p[7], 16).expect("splitId"),
        split_packet_index: p[8].parse().expect("splitIdx"),
        data: if p[9] == "-" { Vec::new() } else { unhex(p[9]) },
    }
}

fn fields_to(p: &InternalPacket) -> String {
    format!(
        "{}|{}|{:06x}|{:06x}|{:06x}|{}|{}|{:04x}|{}|{}",
        p.reliability,
        p.data_bit_length,
        p.reliable_message_number,
        p.sequencing_index,
        p.ordering_index,
        p.ordering_channel,
        p.split_packet_count,
        p.split_packet_id,
        p.split_packet_index,
        if p.data.is_empty() {
            "-".to_string()
        } else {
            hex(&p.data)
        }
    )
}

#[test]
fn golden_reliability_write() {
    let json = read_golden("net/reliability_cases.json");
    let list = cases(&json, "rel_write");
    assert_eq!(list.len(), 11);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 13, "rel_write args: {args}");
        let packet = fields_from(&p[..10]);
        let expected_bytes = unhex(p[10]);
        let expected_written: usize = p[11].parse().expect("bits");
        let expected_header: usize = p[12].parse().expect("header");
        assert_eq!(get_message_header_length_bits(&packet), expected_header);
        let mut bs = BitStream::new();
        let written = write_to_bit_stream(&packet, &mut bs);
        assert_eq!(written, expected_written, "written bits: {args}");
        assert_eq!(hex(bs.data()), hex(&expected_bytes), "bytes: {args}");
    }
}

#[test]
fn golden_reliability_parse() {
    let json = read_golden("net/reliability_cases.json");
    let list = cases(&json, "rel_parse");
    assert_eq!(list.len(), 11);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 11, "rel_parse args: {args}");
        let bytes = unhex(p[0]);
        let mut rd = BitStream::from_data(&bytes);
        let parsed = create_internal_packet_from_bit_stream(&mut rd)
            .unwrap_or_else(|| panic!("parse failed: {args}"));
        let expected = fields_from(&p[1..]);
        assert_eq!(fields_to(&parsed), fields_to(&expected), "parsed: {args}");
        assert_eq!(
            rd.number_of_unread_bits(),
            0,
            "consume all bytes in golden stream: {args}"
        );
    }
}

#[test]
fn golden_reliability_parse_failures() {
    let json = read_golden("net/reliability_cases.json");
    let list = cases(&json, "rel_parse_fail");
    assert_eq!(list.len(), 3);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 2);
        assert_eq!(p[1], "1", "golden 记录的应失败标志");
        let bytes = unhex(p[0]);
        let mut rd = BitStream::from_data(&bytes);
        assert!(
            create_internal_packet_from_bit_stream(&mut rd).is_none(),
            "应解析失败: {args}"
        );
    }
}
