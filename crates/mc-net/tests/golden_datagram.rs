//! RakNet DatagramHeaderFormat + RangeList 对拍（PORT-NET-016，L0）。

use mc_net::bitstream::BitStream;
use mc_net::raknet::datagram::*;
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

fn header_from_csv(csv: &str) -> DatagramHeaderFormat {
    let f: Vec<&str> = csv.split(',').collect();
    assert_eq!(f.len(), 9, "header csv: {csv}");
    DatagramHeaderFormat {
        is_valid: f[0] == "1",
        is_ack: f[1] == "1",
        is_nak: f[2] == "1",
        is_packet_pair: f[3] == "1",
        is_continuous_send: f[4] == "1",
        needs_b_and_as: f[5] == "1",
        has_b_and_as: f[6] == "1",
        as_value: f32::from_bits(u32::from_str_radix(f[7], 16).expect("as bits")),
        datagram_number: u32::from_str_radix(f[8], 16).expect("datagram number"),
    }
}

fn header_to_csv(h: &DatagramHeaderFormat) -> String {
    format!(
        "{},{},{},{},{},{},{},{:08x},{:06x}",
        u8::from(h.is_valid),
        u8::from(h.is_ack),
        u8::from(h.is_nak),
        u8::from(h.is_packet_pair),
        u8::from(h.is_continuous_send),
        u8::from(h.needs_b_and_as),
        u8::from(h.has_b_and_as),
        h.as_value.to_bits(),
        h.datagram_number
    )
}

fn numbers_from(csv: &str) -> Vec<u32> {
    if csv == "-" || csv.is_empty() {
        return Vec::new();
    }
    csv.split(',').map(|s| s.parse().expect("number")).collect()
}

fn build_ranges(csv: &str) -> RangeList {
    let mut rl = RangeList::default();
    for n in numbers_from(csv) {
        rl.insert(n);
    }
    rl
}

fn ranges_to_text(rl: &RangeList) -> String {
    if rl.ranges.is_empty() {
        "-".to_string()
    } else {
        rl.ranges
            .iter()
            .map(|(min, max)| format!("{min}-{max}"))
            .collect::<Vec<_>>()
            .join(";")
    }
}

fn ranges_from_text(csv: &str) -> RangeList {
    let mut rl = RangeList::default();
    if csv != "-" && !csv.is_empty() {
        for tok in csv.split(';') {
            let (min, max) = tok.split_once('-').expect("min-max");
            rl.ranges
                .push((min.parse().expect("min"), max.parse().expect("max")));
        }
    }
    rl
}

#[test]
fn golden_dhf() {
    let json = read_golden("net/datagram_cases.json");
    let serialize_cases = cases(&json, "dhf_serialize");
    assert_eq!(serialize_cases.len(), 6);
    for args in serialize_cases {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 3, "dhf_serialize args: {args}");
        let h = header_from_csv(p[0]);
        let mut bs = BitStream::new();
        h.serialize(&mut bs);
        assert_eq!(hex(bs.data()), p[1], "bytes: {args}");
        assert_eq!(bs.number_of_bits_used().to_string(), p[2], "bits: {args}");
    }

    let parse_cases = cases(&json, "dhf_parse");
    assert_eq!(parse_cases.len(), 6);
    for args in parse_cases {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 3, "dhf_parse args: {args}");
        let mut bs = BitStream::from_data(&unhex(p[0]));
        let h = DatagramHeaderFormat::deserialize(&mut bs).expect("parse");
        assert_eq!(bs.read_offset().to_string(), p[1], "consumed bits: {args}");
        assert_eq!(header_to_csv(&h), p[2], "fields: {args}");
    }
}

#[test]
fn golden_rangelist_build() {
    let json = read_golden("net/datagram_cases.json");
    let list = cases(&json, "rangelist_build");
    assert_eq!(list.len(), 6);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 6, "rangelist_build args: {args}");
        let numbers = p[0];
        let max_bits: usize = p[1].parse().expect("max bits");
        let clear = p[2] == "1";
        let mut rl = build_ranges(numbers);
        let mut bs = BitStream::new();
        let bits = rl.serialize(&mut bs, max_bits, clear);
        assert_eq!(hex(bs.data()), p[3], "bytes: {args}");
        assert_eq!(bits.to_string(), p[4], "bits: {args}");
        assert_eq!(ranges_to_text(&rl), p[5], "ranges after: {args}");
    }
}

#[test]
fn golden_rangelist_parse() {
    let json = read_golden("net/datagram_cases.json");
    let list = cases(&json, "rangelist_parse");
    assert_eq!(list.len(), 2);
    for args in list {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 3, "rangelist_parse args: {args}");
        let mut bs = BitStream::from_data(&unhex(p[0]));
        let mut rl = RangeList::default();
        let ok = rl.deserialize(&mut bs);
        assert_eq!(if ok { "1" } else { "0" }, p[2], "ok: {args}");
        if ok {
            assert_eq!(ranges_to_text(&rl), p[1], "ranges: {args}");
        } else {
            assert_eq!(p[1], "-");
        }
    }
}

#[test]
fn golden_ack_nak_blocks() {
    let json = read_golden("net/datagram_cases.json");

    let ack_cases = cases(&json, "ack_block");
    assert_eq!(ack_cases.len(), 3);
    for args in ack_cases {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 7, "ack_block args: {args}");
        let has_b = p[0] == "1";
        let as_value = f32::from_bits(u32::from_str_radix(p[1], 16).expect("as bits"));
        let numbers = p[2];
        let max_bits: usize = p[3].parse().expect("max bits");
        let mut rl = build_ranges(numbers);
        let original_ranges = ranges_to_text(&rl);
        let (bytes, bits) = serialize_ack(has_b, as_value, &mut rl, max_bits);
        assert_eq!(hex(&bytes), p[4], "bytes: {args}");
        assert_eq!(bits.to_string(), p[5], "bits: {args}");
        assert_eq!(ranges_to_text(&rl), p[6], "ranges after clear: {args}");
        let (h, parsed) = parse_ack(&bytes).unwrap_or_else(|| panic!("parse ack: {args}"));
        assert!(h.is_ack && !h.is_nak);
        assert_eq!(h.has_b_and_as, has_b);
        if has_b {
            assert_eq!(h.as_value.to_bits(), as_value.to_bits());
        }
        assert_eq!(
            ranges_to_text(&parsed),
            original_ranges,
            "parsed ranges: {args}"
        );
        assert_eq!(ranges_from_text(&original_ranges), parsed);
    }

    let nak_cases = cases(&json, "nak_block");
    assert_eq!(nak_cases.len(), 2);
    for args in nak_cases {
        let p: Vec<&str> = args.split('|').collect();
        assert_eq!(p.len(), 5, "nak_block args: {args}");
        let numbers = p[0];
        let max_bits: usize = p[1].parse().expect("max bits");
        let mut rl = build_ranges(numbers);
        let original_ranges = ranges_to_text(&rl);
        let (bytes, bits) = serialize_nak(&mut rl, max_bits);
        assert_eq!(hex(&bytes), p[2], "bytes: {args}");
        assert_eq!(bits.to_string(), p[3], "bits: {args}");
        assert_eq!(ranges_to_text(&rl), p[4], "ranges after clear: {args}");
        let (h, parsed) = parse_nak(&bytes).unwrap_or_else(|| panic!("parse nak: {args}"));
        assert!(h.is_nak && !h.is_ack);
        assert_eq!(
            ranges_to_text(&parsed),
            original_ranges,
            "parsed ranges: {args}"
        );
        assert!(parse_ack(&bytes).is_none());
    }
}
