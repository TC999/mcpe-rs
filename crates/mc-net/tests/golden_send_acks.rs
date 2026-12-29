//! RakNet SendACKs 报文组装对拍（PORT-NET-028，L0）。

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

fn ranges_text(st: &SendAcksState) -> String {
    let s = st
        .acknowledgements()
        .ranges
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
                let reset_mtu: u32 = a[0].parse().expect("reset_mtu");
                let s = SendAcksState::new(reset_mtu);
                outs.push(s.congestion().get_mtu().to_string());
                st = Some(s);
            }
            "sa" => {
                let s = st.as_mut().expect("sa 需在 m 之后");
                s.insert_acknowledgement(a[0].parse().expect("msg"));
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
                outs.push(format!("{}|{}", fs, ranges_text(s)));
            }
            "o" => {
                let s = st.as_ref().expect("o 需在 m 之后");
                outs.push(s.congestion().get_oldest_unsent_ack().to_string());
            }
            "rs" => {
                let s = st.as_ref().expect("rs 需在 m 之后");
                outs.push(ranges_text(s));
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_send_acks_matches_cpp() {
    let json = read_golden("net/send_acks_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "send_acks");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 6, "golden send_acks 用例数");
}
