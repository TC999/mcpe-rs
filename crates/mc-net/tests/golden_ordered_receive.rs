//! RakNet ordered/sequenced 接收投递对拍（PORT-NET-022，L0）。

use mc_net::raknet::ordered_receive::*;
use mc_net::raknet::reliability::InternalPacket;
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
    let mut st = OrderedReceiveState::new();
    let mut outs: Vec<String> = Vec::new();
    for tok in prog.split(';') {
        if tok.is_empty() {
            continue;
        }
        let (op, argstr) = match tok.split_once(':') {
            Some((o, a)) => (o, a),
            None => (tok, ""),
        };
        if op != "p" {
            panic!("未知 op: {op}");
        }
        let a: Vec<u64> = argstr
            .split(',')
            .map(|s| s.parse::<u64>().expect("arg"))
            .collect();
        let reliability = a[0] as u8;
        let channel = a[1] as u8;
        let oi = a[2] as u32;
        let si = a[3] as u32;
        let tag = a[4] as u8;
        let action = st.process(InternalPacket {
            reliability,
            ordering_channel: channel,
            ordering_index: oi,
            sequencing_index: si,
            data: vec![tag],
            ..Default::default()
        });
        let code = match action {
            OrderedReceiveAction::NotHandled => "N",
            OrderedReceiveAction::Delivered => "D",
            OrderedReceiveAction::Buffered => "B",
            OrderedReceiveAction::Dropped => "X",
        };
        let delivered = st.take_output();
        let tags = if delivered.is_empty() {
            "-".to_string()
        } else {
            delivered
                .iter()
                .map(|p| p.data[0].to_string())
                .collect::<Vec<_>>()
                .join("/")
        };
        let ch = (channel as usize).min(31);
        outs.push(format!(
            "{},{:06x},{:06x},{},{}",
            code,
            st.ordered_read_index(ch),
            st.highest_sequenced_read_index(ch),
            st.heap_len(ch),
            tags
        ));
    }
    outs.join("|")
}

#[test]
fn golden_ordered_receive_matches_cpp() {
    let json = read_golden("net/ordered_receive_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "ordered_recv");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 7, "golden ordered_receive 用例数");
}
