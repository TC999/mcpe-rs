//! 网络包 codec 第三批对拍（PORT-NET-004，L0 字节级）：移动/实体生成/装备。

use mc_net::bitstream::BitStream;
use mc_net::packet::*;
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

fn fbits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn check_write(json: &str, case: &str, bs: &BitStream) {
    let (expect_hex, expect_bits) = sfield(case_line(json, case), "args")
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
    let (payload_hex, expect) = sfield(case_line(json, case), "args")
        .split_once('|')
        .expect("read args 需为 payload|fields");
    (
        BitStream::from_data(&unhex(payload_hex)),
        expect.to_string(),
    )
}

#[test]
fn golden_packets_c_match_cpp() {
    let json = read_golden("net/packet_c_cases.json");

    // ---- 写 ----
    {
        let mut bs = BitStream::new();
        MoveEntityPacket::default().write(&mut bs);
        check_write(&json, "moveentity_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        MoveEntityPacketPosRot {
            entity_id: 42,
            x: 1.5,
            y: 64.25,
            z: -3.75,
            x_rot: -45.0,
            y_rot: 90.0,
            has_rot: true,
        }
        .write(&mut bs);
        check_write(&json, "moveentityposrot_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        MovePlayerPacket {
            entity_id: 7,
            x: 1.5,
            y: 64.25,
            z: -3.75,
            x_rot: -45.5,
            y_rot: 90.25,
        }
        .write(&mut bs);
        check_write(&json, "moveplayer_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        AddEntityPacket {
            entity_id: 42,
            type_: 300,
            x: 1.5,
            y: 64.25,
            z: -3.75,
            xd: 1.0,
            yd: -0.5,
            zd: 10.0,
            data: 1,
        }
        .write(&mut bs);
        check_write(&json, "addentity_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        AddEntityPacket {
            entity_id: 7,
            type_: 10,
            x: 0.5,
            y: 70.0,
            z: 2.0,
            xd: 0.0,
            yd: 0.0,
            zd: 0.0,
            data: 0,
        }
        .write(&mut bs);
        check_write(&json, "addentity_nomove_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        AddItemEntityPacket {
            id: 42,
            item_id: 256,
            item_count: 1,
            aux_value: 3,
            x: 1.5,
            y: 64.25,
            z: -3.75,
            xa: -5,
            ya: 0,
            za: 7,
        }
        .write(&mut bs);
        check_write(&json, "additementity_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        AddPaintingPacket {
            entity_id: 42,
            x_tile: 10,
            y_tile: 64,
            z_tile: -20,
            dir: 2,
            motive: "Kebab".to_string(),
        }
        .write(&mut bs);
        check_write(&json, "addpainting_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        RemovePlayerPacket {
            entity_id: 42,
            owner: 0x1122_3344_5566_7788,
        }
        .write(&mut bs);
        check_write(&json, "removeplayer_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        PlayerEquipmentPacket {
            entity_id: 42,
            item_id: 260,
            item_aux_value: 3,
        }
        .write(&mut bs);
        check_write(&json, "playerequipment_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        PlayerArmorEquipmentPacket {
            entity_id: 42,
            head: 1,
            torso: 2,
            legs: 3,
            feet: 4,
        }
        .write(&mut bs);
        check_write(&json, "playerarmorequipment_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        UpdateArmorPacket.write(&mut bs);
        check_write(&json, "updatearmor_write", &bs);
    }

    // ---- 读 ----
    {
        let (mut rd, expect) = read_stream(&json, "moveentity_read");
        let p = MoveEntityPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{}",
                p.entity_id,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z),
                fbits(p.x_rot),
                fbits(p.y_rot),
                u8::from(p.has_rot)
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "moveentityposrot_read");
        let p = MoveEntityPacketPosRot::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{}",
                p.entity_id,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z),
                fbits(p.y_rot),
                fbits(p.x_rot)
            ),
            expect
        );
        assert!(p.has_rot);
    }
    {
        let (mut rd, expect) = read_stream(&json, "moveplayer_read");
        let p = MovePlayerPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{}",
                p.entity_id,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z),
                fbits(p.y_rot),
                fbits(p.x_rot)
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "addentity_read");
        let p = AddEntityPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{};{};{}",
                p.entity_id,
                p.type_,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z),
                p.data,
                fbits(p.xd),
                fbits(p.yd),
                fbits(p.zd)
            ),
            expect
        );
        assert!(p.has_movement_data());
    }
    {
        let (mut rd, expect) = read_stream(&json, "addentity_nomove_read");
        let p = AddEntityPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{};{};{}",
                p.entity_id,
                p.type_,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z),
                p.data,
                fbits(p.xd),
                fbits(p.yd),
                fbits(p.zd)
            ),
            expect
        );
        assert!(!p.has_movement_data());
    }
    {
        let (mut rd, expect) = read_stream(&json, "additementity_read");
        let p = AddItemEntityPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{};{};{};{}",
                p.id,
                p.item_id,
                p.item_count,
                p.aux_value,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z),
                p.xa,
                p.ya,
                p.za
            ),
            expect
        );
        assert_eq!(p.xa(), -5.0 / 128.0);
    }
    {
        let (mut rd, expect) = read_stream(&json, "addpainting_read");
        let p = AddPaintingPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{}",
                p.entity_id, p.x_tile, p.y_tile, p.z_tile, p.dir, p.motive
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "removeplayer_read");
        let p = RemovePlayerPacket::read(&mut rd);
        assert_eq!(format!("{};{}", p.entity_id, p.owner), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "playerequipment_read");
        let p = PlayerEquipmentPacket::read(&mut rd);
        assert_eq!(
            format!("{};{};{}", p.entity_id, p.item_id, p.item_aux_value),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "playerarmorequipment_read");
        let p = PlayerArmorEquipmentPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{}",
                p.entity_id, p.head, p.torso, p.legs, p.feet
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "updatearmor_read");
        let _ = UpdateArmorPacket::read(&mut rd);
        assert_eq!("ok", expect);
    }
}
