//! RakNet 可靠消息号接收窗口对拍（PORT-NET-021，L0）。

use mc_net::raknet::receive_window::*;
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

fn state(window: &ReceivedPacketWindow) -> String {
    let bits: String = window
        .queue_snapshot()
        .iter()
        .map(|b| if *b { '1' } else { '0' })
        .collect();
    format!(
        "{:06x},{},{}",
        window.received_packets_base_index(),
        window.queue_len(),
        if bits.is_empty() {
            "-".to_string()
        } else {
            bits
        }
    )
}

fn eval(prog: &str) -> String {
    let mut window = ReceivedPacketWindow::new();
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
            "p" => {
                let result = window.process_packet(a[0] as u8, a[1] as u8, a[2] as u32);
                let code = match result {
                    ReceiveWindowResult::Accepted => "A",
                    ReceiveWindowResult::Duplicate => "D",
                    ReceiveWindowResult::InvalidOrderingChannel => "C",
                    ReceiveWindowResult::HoleCountTooHigh => "H",
                };
                outs.push(format!("{code},{}", state(&window)));
            }
            "q" => outs.push(state(&window)),
            "r" => window.request_reset(),
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_receive_window_matches_cpp() {
    let json = read_golden("net/receive_window_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "recv_window");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 7, "golden receive_window 用例数");
}
