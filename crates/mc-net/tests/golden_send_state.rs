//! RakNet 发送侧状态对拍（PORT-NET-020，L0）：写索引分配与堆权重。

use mc_net::raknet::send_state::*;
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
    let mut ordering = OrderingWriteState::new();
    let mut heap = OutgoingPacketBuffer::new();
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
            "o" => {
                let r = ordering.assign(a[0] as u8, a[1] as u8);
                outs.push(format!(
                    "{}:{}:{}",
                    u8::from(r.sets_ordering_channel),
                    r.ordering_index
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                    r.sequencing_index
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "-".to_string())
                ));
            }
            "q" => {
                let mut ch = a[0] as usize;
                if ch >= 32 {
                    ch = 0;
                }
                outs.push(format!(
                    "{}:{}",
                    ordering.ordered_write_index(ch),
                    ordering.sequenced_write_index(ch)
                ));
            }
            "g" => outs.push(heap.get_next_weight(a[0] as usize).to_string()),
            "gp" => {
                let p = a[0] as usize;
                let w = heap.get_next_weight(p);
                heap.push(w, p as u8);
                outs.push(w.to_string());
            }
            "pp" => heap.push(a[0], a[1] as u8),
            "k" => match (heap.peek_weight(), heap.peek_priority()) {
                (Some(w), Some(p)) => outs.push(format!("{w}:{p}")),
                _ => outs.push("EMPTY".to_string()),
            },
            "po" => match heap.pop() {
                Some((w, p)) => outs.push(format!("{w}:{p}")),
                None => outs.push("EMPTY".to_string()),
            },
            "z" => outs.push(heap.len().to_string()),
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_send_state_matches_cpp() {
    let json = read_golden("net/send_state_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "send_state");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 7, "golden send_state 用例数");
}
