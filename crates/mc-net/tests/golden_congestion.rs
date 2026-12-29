//! RakNet CCRakNetSlidingWindow 对拍（PORT-NET-017，L0）：golden 由真实
//! `CCRakNetSlidingWindow.cpp` 执行操作程序生成。

use mc_net::raknet::congestion::CCRakNetSlidingWindow;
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

fn eval(prog: &str) -> String {
    let mut cc = CCRakNetSlidingWindow::new();
    let mut outs: Vec<String> = Vec::new();
    for tok in prog.split(';') {
        if tok.is_empty() {
            continue;
        }
        let (op, argstr) = match tok.split_once(':') {
            Some((o, a)) => (o, a),
            None => (tok, ""),
        };
        let a: Vec<u64> = if argstr.is_empty() {
            Vec::new()
        } else {
            argstr
                .split(',')
                .map(|s| s.parse::<u64>().expect("arg"))
                .collect()
        };
        match op {
            "i" => cc.init(0, a[0] as u32),
            "u" => cc.update(a[0], a[1] != 0),
            "rb" => outs.push(
                cc.get_retransmission_bandwidth(a[0], a[1], a[2] as u32, a[3] != 0)
                    .to_string(),
            ),
            "tb" => outs.push(
                cc.get_transmission_bandwidth(a[0], a[1], a[2] as u32, a[3] != 0)
                    .to_string(),
            ),
            "sa" => outs.push(if cc.should_send_acks(a[0], a[1]) {
                "1".to_string()
            } else {
                "0".to_string()
            }),
            "n" => outs.push(cc.get_next_datagram_sequence_number().to_string()),
            "inc" => outs.push(
                cc.get_and_increment_next_datagram_sequence_number()
                    .to_string(),
            ),
            "gp" => {
                let mut skipped = 0u32;
                let ok = cc.on_got_packet(a[0] as u32, a[1] != 0, a[2], a[3] as u32, &mut skipped);
                outs.push(format!("{}:{}", u8::from(ok), skipped));
            }
            "rs" => cc.on_resend(a[0]),
            "nk" => cc.on_nak(a[0], a[1] as u32),
            "da" => cc.on_duplicate_ack(a[0], a[1] as u32),
            "ack" => cc.on_ack(a[0], a[1], false, 0.0, 0.0, 0.0, a[2] != 0, a[3] as u32),
            "ga" => {
                let mut has = false;
                let mut b = 0.0;
                let mut as_val = 0.0;
                cc.on_send_ack_get_b_and_as(0, &mut has, &mut b, &mut as_val);
                outs.push(format!(
                    "{}:{}:{}",
                    u8::from(has),
                    b.to_bits(),
                    as_val.to_bits()
                ));
            }
            "sack" => cc.on_send_ack(a[0], a[1] as u32),
            "snack" => cc.on_send_nack(a[0], a[1] as u32),
            "sb" => cc.on_send_bytes(a[0], a[1] as u32),
            "gpp" => cc.on_got_packet_pair(a[0] as u32, a[1] as u32, a[2]),
            "rto" => outs.push(cc.get_rto_for_retransmission().to_string()),
            "rtt" => outs.push(format!("{:016x}", cc.get_rtt().to_bits())),
            "mtu" => outs.push(cc.get_mtu().to_string()),
            "smtu" => cc.set_mtu(a[0] as u32),
            "sst" => outs.push(if cc.get_is_in_slow_start() {
                "1".to_string()
            } else {
                "0".to_string()
            }),
            "gt" => outs.push(
                if CCRakNetSlidingWindow::greater_than(a[0] as u32, a[1] as u32) {
                    "1".to_string()
                } else {
                    "0".to_string()
                },
            ),
            "lt" => outs.push(
                if CCRakNetSlidingWindow::less_than(a[0] as u32, a[1] as u32) {
                    "1".to_string()
                } else {
                    "0".to_string()
                },
            ),
            "lrr" => outs.push(format!(
                "{:016x}",
                cc.get_local_receive_rate(a[0]).to_bits()
            )),
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join(",")
}

#[test]
fn golden_congestion_matches_cpp() {
    let json = read_golden("net/congestion_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "cc");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 6, "golden congestion 用例数");
}
