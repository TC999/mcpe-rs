//! RakPeer 离线消息交付分流对拍（PORT-NET-030，L0）。

use mc_net::raknet::offline::{
    connection_attempt_failure, out_of_band_delivery, RequestedConnection,
};
use mc_net::raknet_instance::SystemAddress;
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

fn eval(prog: &str) -> String {
    let mut queue: Vec<RequestedConnection> = Vec::new();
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
            "oob" => {
                let data = unhex(a[0]);
                match out_of_band_delivery(&data) {
                    Some(r) => outs.push(format!(
                        "OK,{},{},{}",
                        r.guid,
                        u8::from(r.is_advertise),
                        hex(&r.data)
                    )),
                    None => outs.push("NONE".to_string()),
                }
            }
            "push" => {
                queue.push(RequestedConnection {
                    action_to_take: a[0].parse().expect("action"),
                    system_address: SystemAddress {
                        binary_address: a[1].parse().expect("addr"),
                        port: 0,
                    },
                });
            }
            "cf" => {
                let data = unhex(a[0]);
                let addr = SystemAddress {
                    binary_address: a[1].parse().expect("addr"),
                    port: 0,
                };
                match connection_attempt_failure(&data, addr, &mut queue) {
                    Some(r) => outs.push(
                        format!("OK,{},{},", r.id, r.guid)
                            .trim_end_matches(',')
                            .to_string(),
                    ),
                    None => outs.push("NO".to_string()),
                }
            }
            "q" => {
                let items: Vec<String> = queue
                    .iter()
                    .map(|e| format!("{}@{}", e.action_to_take, e.system_address.binary_address))
                    .collect();
                outs.push(format!("{}=[{}]", queue.len(), items.join(",")));
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_offline_delivery_matches_cpp() {
    let json = read_golden("net/offline_delivery_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "offline_delivery");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 7, "golden offline_delivery 用例数");
}
