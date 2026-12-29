//! RakNet ReliabilityLayer::Send 管线对拍（PORT-NET-024，L0）。

use mc_net::raknet::send_layer::SendLayerState;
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

fn fix_priority(prio: u8) -> u8 {
    let mut p = if prio > 4 { 1 } else { prio };
    if p >= 4 {
        p = 1;
    }
    p
}

fn eval(prog: &str) -> String {
    let mut st: Option<SendLayerState> = None;
    let mut outs: Vec<String> = Vec::new();
    for tok in prog.split(';') {
        if tok.is_empty() {
            continue;
        }
        let (op, argstr) = match tok.split_once(':') {
            Some((o, a)) => (o, a),
            None => (tok, ""),
        };
        match op {
            "s" => {
                let a: Vec<&str> = argstr.split(',').collect();
                let bits: u32 = a[0].parse().expect("bits");
                let prio: u8 = a[1].parse().expect("prio");
                let rel: u8 = a[2].parse().expect("rel");
                let chan: u8 = a[3].parse().expect("chan");
                let reset_mtu: u32 = a[4].parse().expect("mtu");
                let data = if a[5] == "-" { Vec::new() } else { unhex(a[5]) };
                let state = st.get_or_insert_with(|| SendLayerState::new(reset_mtu));
                assert_eq!(state.congestion_mtu(), reset_mtu.wrapping_sub(28));
                let out = state.send(bits, prio, rel, chan, &data);
                let oi = out
                    .ordering_index
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".to_string());
                let si = out
                    .sequencing_index
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".to_string());
                let chunks: Vec<String> = out
                    .chunks
                    .iter()
                    .map(|c| {
                        format!(
                            "{}:{}:{}:{:04x}:{}:{}",
                            c.weight,
                            c.data_bit_length,
                            c.split_packet_index,
                            c.split_packet_id,
                            c.split_packet_count,
                            hex(&c.data)
                        )
                    })
                    .collect();
                let chunks_s = if chunks.is_empty() {
                    "-".to_string()
                } else {
                    chunks.join("/")
                };
                let fp = fix_priority(prio) as usize;
                let msg = state.message_in_send_buffer[fp];
                let bytes = state.bytes_in_send_buffer[fp] as u64;
                outs.push(format!(
                    "{},{},{},{},{},{},{},{}",
                    u8::from(out.accepted),
                    u8::from(out.split),
                    out.reliability,
                    oi,
                    si,
                    msg,
                    bytes,
                    chunks_s
                ));
            }
            "k" => {
                let state = st.as_ref().expect("k 需在 s 之后");
                match (state.heap.peek_weight(), state.heap.peek_priority()) {
                    (Some(w), Some(p)) => outs.push(format!("{w}:{p}")),
                    _ => outs.push("EMPTY".to_string()),
                }
            }
            "q" => {
                let state = st.as_ref().expect("q 需在 s 之后");
                let mut chan: usize = argstr.parse().expect("chan");
                if chan >= 32 {
                    chan = 0;
                }
                outs.push(format!(
                    "{}:{}",
                    state.ordering.ordered_write_index(chan),
                    state.ordering.sequenced_write_index(chan)
                ));
            }
            "st" => {
                let state = st.as_ref().expect("st 需在 s 之后");
                let bytes: Vec<String> = state
                    .bytes_in_send_buffer
                    .iter()
                    .map(|b| format!("{}", *b as u64))
                    .collect();
                let msgs: Vec<String> = state
                    .message_in_send_buffer
                    .iter()
                    .map(|m| m.to_string())
                    .collect();
                let mut all = msgs;
                all.extend(bytes);
                outs.push(all.join(","));
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_send_layer_matches_cpp() {
    let json = read_golden("net/send_layer_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "send_layer");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 10, "golden send_layer 用例数");
}
