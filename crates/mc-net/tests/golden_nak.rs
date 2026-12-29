//! RakNet NAK 发送与 datagram 到达对拍（PORT-NET-029，L0）。

use mc_net::raknet::ack::SendAcksState;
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

fn ranges_text(ranges: &[(u32, u32)]) -> String {
    let s = ranges
        .iter()
        .map(|(min, max)| format!("{min}-{max}"))
        .collect::<Vec<_>>()
        .join(";");
    if s.is_empty() {
        "-".to_string()
    } else {
        s
    }
}

fn eval(prog: &str) -> String {
    let mut st: Option<SendAcksState> = None;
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
            "m" => {
                let s = SendAcksState::new(a[0].parse().expect("reset_mtu"));
                outs.push(s.congestion().get_mtu().to_string());
                st = Some(s);
            }
            "dg" => {
                let s = st.as_mut().expect("dg 需在 m 之后");
                let r = s.on_got_datagram(
                    a[0].parse().expect("dn"),
                    a[1] != "0",
                    a[2] != "0",
                    a[3] != "0",
                    a[4].parse().expect("time"),
                    a[5].parse().expect("len"),
                );
                match r {
                    Some(skipped) => outs.push(format!("OK,{skipped}")),
                    None => outs.push("ERR".to_string()),
                }
            }
            "sn" => {
                let s = st.as_mut().expect("sn 需在 m 之后");
                let frame = s.send_naks();
                let f = match frame {
                    Some(bytes) => hex(&bytes),
                    None => "-".to_string(),
                };
                let nk = ranges_text(&s.naks().ranges);
                outs.push(format!("{f}|{nk}"));
            }
            "go" => {
                let s = st.as_mut().expect("go 需在 m 之后");
                let time: u64 = a[0].parse().expect("time");
                let frames = s.send_acks(time);
                let fs = if frames.is_empty() {
                    "-".to_string()
                } else {
                    frames.iter().map(|f| hex(f)).collect::<Vec<_>>().join("/")
                };
                outs.push(format!(
                    "{}|{}",
                    fs,
                    ranges_text(&s.acknowledgements().ranges)
                ));
            }
            "ak" => {
                let s = st.as_ref().expect("ak 需在 m 之后");
                outs.push(ranges_text(&s.acknowledgements().ranges));
            }
            "nk" => {
                let s = st.as_ref().expect("nk 需在 m 之后");
                outs.push(ranges_text(&s.naks().ranges));
            }
            "needs" => {
                let s = st.as_ref().expect("needs 需在 m 之后");
                outs.push(if s.remote_system_needs_b_and_as() {
                    "1".to_string()
                } else {
                    "0".to_string()
                });
            }
            "t" => {
                let s = st.as_ref().expect("t 需在 m 之后");
                outs.push(s.next_ack_time_to_send().to_string());
            }
            "o" => {
                let s = st.as_ref().expect("o 需在 m 之后");
                outs.push(s.congestion().get_oldest_unsent_ack().to_string());
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_nak_matches_cpp() {
    let json = read_golden("net/nak_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "nak");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 9, "golden nak 用例数");
}
