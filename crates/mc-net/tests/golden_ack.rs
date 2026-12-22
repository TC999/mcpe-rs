//! RakNet ACK 处理对拍（PORT-NET-027，L0）。

use mc_net::raknet::ack::*;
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

fn hex(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len() * 2);
    for b in data {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn rx_state(st: &AckReceiveState) -> String {
    let outs = if st.output_queue().is_empty() {
        "-".to_string()
    } else {
        st.output_queue()
            .iter()
            .map(|d| hex(d))
            .collect::<Vec<_>>()
            .join("/")
    };
    format!(
        "msgs={};bytes={};acked={};outs={};unack={};empty={}",
        st.messages_in_resend_buffer(),
        st.bytes_in_resend_buffer(),
        st.total_user_data_bytes_acked() as u64,
        outs,
        st.resend_list().unacknowledged_bytes(),
        if st.resend_list().is_resend_queue_empty() {
            1
        } else {
            0
        }
    )
}

fn eval(prog: &str) -> String {
    let mut rx = AckReceiveState::new();
    let mut tx = AckSendState::new();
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
            "st" => {
                let p = ResendBufferPacket {
                    reliability: a[1].parse().expect("rel"),
                    data_bit_length: a[2].parse().expect("dataBits"),
                    header_length: a[3].parse().expect("headerBits"),
                    send_receipt_serial: a[4].parse().expect("serial"),
                    split_packet_count: a[5].parse().expect("splitCnt"),
                    split_packet_index: a[6].parse().expect("splitIdx"),
                };
                rx.store_packet(
                    a[0].parse().expect("msg"),
                    p,
                    a[7].parse().expect("time"),
                    a[8] != "0",
                );
            }
            "ack" => outs.push(if rx.receive_ack(argstr.parse().expect("msg")) {
                "1".to_string()
            } else {
                "0".to_string()
            }),
            "rs" => outs.push(rx_state(&rx)),
            "sa" => tx.send_acknowledgement_packet(
                a[0].parse().expect("msg"),
                a[1].parse().expect("time"),
            ),
            "aw" => outs.push(if tx.are_acks_waiting() {
                "1".to_string()
            } else {
                "0".to_string()
            }),
            "ss" => {
                let ranges = tx
                    .acknowledgements()
                    .ranges
                    .iter()
                    .map(|(min, max)| format!("{min}-{max}"))
                    .collect::<Vec<_>>()
                    .join(";");
                let ranges = if ranges.is_empty() {
                    "-".to_string()
                } else {
                    ranges
                };
                outs.push(format!("{}|{}", tx.next_ack_time_to_send(), ranges));
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_ack_matches_cpp() {
    let json = read_golden("net/ack_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "ack");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 8, "golden ack 用例数");
}
