//! RakPeer requestedConnectionQueue 重试对拍（PORT-NET-032，L0）。

use mc_net::raknet::connection_state::PeerAddress;
use mc_net::raknet::requested_connection::*;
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

fn q_state(q: &RequestedConnectionQueue) -> String {
    let items: Vec<String> = q
        .attempts
        .iter()
        .map(|a| {
            format!(
                "{}@{}:{}:{}:{}",
                a.action_to_take,
                a.system_address.binary_address,
                a.system_address.port,
                a.next_request_time,
                a.requests_made
            )
        })
        .collect();
    format!("{}=[{}]", q.attempts.len(), items.join(","))
}

fn eval(prog: &str) -> String {
    let mut q = RequestedConnectionQueue::new();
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
            "push" => {
                let attempt = RequestedConnectionAttempt {
                    action_to_take: a[0].parse().expect("action"),
                    system_address: PeerAddress::new(
                        a[1].parse().expect("ip"),
                        a[2].parse().expect("port"),
                        a[3].parse().expect("sysIdx"),
                    ),
                    next_request_time: a[4].parse().expect("nextTime"),
                    requests_made: a[5].parse().expect("reqMade"),
                    send_connection_attempt_count: a[6].parse().expect("sendCnt"),
                    time_between_send_connection_attempts_ms: a[7].parse().expect("timeBetween"),
                };
                q.push(attempt);
            }
            "u" => {
                let time: u32 = argstr.parse().expect("time");
                let actions = q.run_update_cycle(time);
                let mut acts: Vec<String> = Vec::new();
                for action in actions {
                    match action {
                        RetryAction::SendAttempt { to, packet } => {
                            acts.push(format!(
                                "S:{}:{}:{}",
                                to.binary_address,
                                to.port,
                                hex(&packet)
                            ));
                        }
                        RetryAction::Removed { failed_notify } => {
                            acts.push(format!("R:{}", u8::from(failed_notify)));
                        }
                    }
                }
                let acts_str = if acts.is_empty() {
                    "-".to_string()
                } else {
                    acts.join("/")
                };
                outs.push(format!("{}|{}", acts_str, q_state(&q)));
            }
            "q" => outs.push(q_state(&q)),
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_requested_connection_matches_cpp() {
    let json = read_golden("net/requested_connection_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "requested_connection");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 6, "golden requested_connection 用例数");
}
