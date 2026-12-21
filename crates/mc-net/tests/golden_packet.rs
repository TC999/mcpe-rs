//! 网络包 codec 第一批对拍（PORT-NET-002，L0 字节级）。
//!
//! golden 由 golden_gen.cpp 的 make_packet_cases() 生成：按源 packet 头 write/read 的
//! 字段序列 + 真实 raknet/BitStream.cpp 产出；read 输入已剥去包 id 字节。

use mc_net::bitstream::BitStream;
use mc_net::packet::*;
use mc_world::item_instance::ItemInstance;
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_golden(relative: &str) -> String {
    let path = workspace_root().join("tests/golden").join(relative);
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

fn case_line<'a>(json: &'a str, case: &str) -> &'a str {
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect();
    assert_eq!(lines.len(), 1, "{case} 用例数");
    lines[0]
}

fn hex(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len() * 2);
    for b in data {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn unhex(h: &str) -> Vec<u8> {
    assert!(h.len() % 2 == 0, "odd hex: {h}");
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).expect("hex"))
        .collect()
}

fn check_write(json: &str, case: &str, bs: &BitStream) {
    let line = case_line(json, case);
    let (expect_hex, expect_bits) = sfield(line, "args")
        .split_once('|')
        .expect("write args 需为 hex|bits");
    assert_eq!(hex(bs.data()), expect_hex, "{case} 字节");
    assert_eq!(
        bs.number_of_bits_used().to_string(),
        expect_bits,
        "{case} 位数"
    );
}

fn read_stream(json: &str, case: &str) -> (BitStream, String) {
    let line = case_line(json, case);
    let (payload_hex, expect) = sfield(line, "args")
        .split_once('|')
        .expect("read args 需为 payload|fields");
    (
        BitStream::from_data(&unhex(payload_hex)),
        expect.to_string(),
    )
}

#[test]
fn golden_packets_match_cpp() {
    let json = read_golden("net/packet_cases.json");

    // ---- 写：包结构 → 线上字节（含 id 字节）+ 位数 ----
    {
        let mut bs = BitStream::new();
        LoginPacket {
            client_name: "Steve".to_string(),
            client_network_version: 34,
            client_network_lowest_supported_version: 30,
        }
        .write(&mut bs);
        check_write(&json, "login_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        LoginStatusPacket { status: 1 }.write(&mut bs);
        check_write(&json, "loginstatus_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        ReadyPacket { type_: 2 }.write(&mut bs);
        check_write(&json, "ready_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        MessagePacket {
            message: "hello world".to_string(),
        }
        .write(&mut bs);
        check_write(&json, "message_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        SetTimePacket { time: 123456 }.write(&mut bs);
        check_write(&json, "settime_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        AnimatePacket {
            entity_id: 42,
            action: 1,
        }
        .write(&mut bs);
        check_write(&json, "animate_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        ChatPacket {
            message: "hello world".to_string(),
            is_system: true,
        }
        .write(&mut bs);
        check_write(&json, "chat_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        DropItemPacket {
            entity_id: 7,
            drop_type: 0,
            item: ItemInstance::new(256, 1, 3),
        }
        .write(&mut bs);
        check_write(&json, "dropitem_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        PlayerActionPacket {
            x: 10,
            y: 64,
            z: -20,
            face: 1,
            action: 0,
            entity_id: 42,
        }
        .write(&mut bs);
        check_write(&json, "playeraction_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        RemoveBlockPacket {
            entity_id: 42,
            x: 10,
            z: -20,
            y: 64,
        }
        .write(&mut bs);
        check_write(&json, "removeblock_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        UpdateBlockPacket {
            x: 10,
            z: -20,
            y: 64,
            block_id: 1,
            block_data: 2,
        }
        .write(&mut bs);
        check_write(&json, "updateblock_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        RequestChunkPacket { x: 10, z: -20 }.write(&mut bs);
        check_write(&json, "requestchunk_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        InteractPacket {
            action: 1,
            source_id: 10,
            target_id: 42,
        }
        .write(&mut bs);
        check_write(&json, "interact_write", &bs);
    }

    // ---- 读：payload 字节 → 字段（默认值 + 读取成功才赋值）----
    {
        let (mut rd, expect) = read_stream(&json, "login_read");
        let p = LoginPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{}",
                p.client_name, p.client_network_version, p.client_network_lowest_supported_version
            ),
            expect
        );
    }
    {
        // 旧版登录包：只有名字 → 版本字段保持默认 -1
        let (mut rd, expect) = read_stream(&json, "login_old_read");
        let p = LoginPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{}",
                p.client_name, p.client_network_version, p.client_network_lowest_supported_version
            ),
            expect
        );
        assert_eq!(p.client_network_version, -1);
    }
    {
        let (mut rd, expect) = read_stream(&json, "loginstatus_read");
        assert_eq!(LoginStatusPacket::read(&mut rd).status.to_string(), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "ready_read");
        assert_eq!(ReadyPacket::read(&mut rd).type_.to_string(), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "message_read");
        assert_eq!(MessagePacket::read(&mut rd).message, expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "settime_read");
        assert_eq!(SetTimePacket::read(&mut rd).time.to_string(), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "animate_read");
        let p = AnimatePacket::read(&mut rd);
        assert_eq!(format!("{};{}", p.action, p.entity_id), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "chat_read");
        assert_eq!(ChatPacket::read(&mut rd).message, expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "dropitem_read");
        let p = DropItemPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{}",
                p.entity_id, p.drop_type, p.item.id, p.item.count, p.item.aux_value
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "playeraction_read");
        let p = PlayerActionPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{}",
                p.action, p.x, p.y, p.z, p.face, p.entity_id
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "removeblock_read");
        let p = RemoveBlockPacket::read(&mut rd);
        assert_eq!(format!("{};{};{};{}", p.entity_id, p.x, p.z, p.y), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "updateblock_read");
        let p = UpdateBlockPacket::read(&mut rd);
        assert_eq!(
            format!("{};{};{};{};{}", p.x, p.z, p.y, p.block_id, p.block_data),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "requestchunk_read");
        let p = RequestChunkPacket::read(&mut rd);
        assert_eq!(format!("{};{}", p.x, p.z), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "interact_read");
        let p = InteractPacket::read(&mut rd);
        assert_eq!(
            format!("{};{};{}", p.action, p.source_id, p.target_id),
            expect
        );
    }
}
