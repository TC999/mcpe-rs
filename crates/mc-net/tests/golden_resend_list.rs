//! RakNet resend 链表对拍（PORT-NET-025，L0）。

use mc_net::raknet::resend_list::{ResendList, ResendPacket};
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
    let mut list = ResendList::new();
    // 程序 id（1-based）→ enum 层句柄（0-based）
    let mut handles: Vec<usize> = Vec::new();
    let mut outs: Vec<String> = Vec::new();
    let disp = |h: usize| h + 1;
    for tok in prog.split(';') {
        if tok.is_empty() {
            continue;
        }
        let (op, argstr) = match tok.split_once(':') {
            Some((o, a)) => (o, a),
            None => (tok, ""),
        };
        let a: Vec<&str> = if argstr.is_empty() {
            Vec::new()
        } else {
            argstr.split(',').collect()
        };
        let handle_of = |item: &str| -> usize {
            let pid: usize = item.parse().expect("id");
            assert!(pid >= 1 && pid <= handles.len(), "未知 packet id {pid}");
            handles[pid - 1]
        };
        match op {
            "p" => {
                let data_bits: u32 = a[0].parse().expect("dataBits");
                let header_bits: u32 = a[1].parse().expect("headerBits");
                let h = list.new_packet(ResendPacket {
                    data_bit_length: data_bits,
                    header_length: header_bits,
                });
                handles.push(h);
            }
            "tail" => list.add_to_list_tail(handle_of(a[0]), a[1] != "0"),
            "ins" => list.insert_packet_into_resend_list(
                handle_of(a[0]),
                a[1].parse().expect("time"),
                a[2] != "0",
                a[3] != "0",
            ),
            "head" => list.move_to_list_head(handle_of(a[0])),
            "rm" => list.remove_from_list(handle_of(a[0]), a[1] != "0"),
            "pop" => list.pop_list_head(a[0] != "0"),
            "empty" => outs.push(if list.is_resend_queue_empty() {
                "1".to_string()
            } else {
                "0".to_string()
            }),
            "s" => {
                let head = list
                    .head()
                    .map(|h| disp(h).to_string())
                    .unwrap_or_else(|| "-".to_string());
                let order = if list.is_resend_queue_empty() {
                    "-".to_string()
                } else {
                    list.order()
                        .into_iter()
                        .map(|h| disp(h).to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                outs.push(format!(
                    "h={};u={};o={}",
                    head,
                    list.unacknowledged_bytes(),
                    order
                ));
            }
            other => panic!("未知 op: {other}"),
        }
    }
    outs.join("|")
}

#[test]
fn golden_resend_list_matches_cpp() {
    let json = read_golden("net/resend_list_cases.json");
    let mut n = 0;
    for line in json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": "))
    {
        assert_eq!(sfield(line, "case"), "resend_list");
        let args = sfield(line, "args");
        let (prog, expected) = args.split_once('|').expect("args 需为 program|expected");
        assert_eq!(eval(prog), expected, "程序: {prog}");
        n += 1;
    }
    assert_eq!(n, 8, "golden resend_list 用例数");
}
