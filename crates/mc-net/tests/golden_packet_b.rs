//! 网络包 codec 第二批对拍（PORT-NET-003，L0 字节级）。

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
fn golden_packets_b_match_cpp() {
    let json = read_golden("net/packet_b_cases.json");

    // ---- 写 ----
    {
        let mut bs = BitStream::new();
        SetEntityMotionPacket {
            id: 42,
            xd: 1.0,
            yd: -0.5,
            zd: 10.0,
        }
        .write(&mut bs);
        check_write(&json, "setentitymotion_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        RemoveEntityPacket { entity_id: 42 }.write(&mut bs);
        check_write(&json, "removeentity_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        TakeItemEntityPacket {
            item_id: 100,
            player_id: 200,
        }
        .write(&mut bs);
        check_write(&json, "takeitementity_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        HurtArmorPacket { dmg: -5 }.write(&mut bs);
        check_write(&json, "hurtarmor_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        SetHealthPacket { health: -20 }.write(&mut bs);
        check_write(&json, "sethealth_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        SetSpawnPositionPacket {
            entity_id: 0,
            x: 10,
            z: -20,
            y: 64,
        }
        .write(&mut bs);
        check_write(&json, "setspawnposition_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        RespawnPacket {
            entity_id: 3,
            x: 1.5,
            y: 64.25,
            z: -3.75,
        }
        .write(&mut bs);
        check_write(&json, "respawn_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        LevelEventPacket {
            event_id: 2000,
            x: 100,
            y: 64,
            z: -200,
            data: 12345,
        }
        .write(&mut bs);
        check_write(&json, "levelevent_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        TileEventPacket {
            x: 10,
            y: 64,
            z: -20,
            b0: 1,
            b1: 2,
        }
        .write(&mut bs);
        check_write(&json, "tileevent_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        EntityEventPacket {
            entity_id: 42,
            event_id: 3,
        }
        .write(&mut bs);
        check_write(&json, "entityevent_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        ExplodePacket {
            x: 10.5,
            y: 64.25,
            z: -20.75,
            r: 3.5,
            to_blow: vec![
                TilePos {
                    x: 10,
                    y: 64,
                    z: -20,
                },
                TilePos {
                    x: 12,
                    y: 66,
                    z: -18,
                },
                TilePos {
                    x: 8,
                    y: 62,
                    z: -22,
                },
            ],
        }
        .write(&mut bs);
        check_write(&json, "explode_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        AdventureSettingsPacket { flags: 17 }.write(&mut bs);
        check_write(&json, "adventuresettings_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        SignUpdatePacket {
            x: 10,
            y: 64,
            z: -20,
            lines: [
                "Hello".to_string(),
                "line2".to_string(),
                String::new(),
                "abcdefghijklmnopqrstuvwxyz".to_string(),
            ],
        }
        .write(&mut bs);
        check_write(&json, "signupdate_write", &bs);
    }

    // ---- 读 ----
    {
        let (mut rd, expect) = read_stream(&json, "setentitymotion_read");
        let p = SetEntityMotionPacket::read(&mut rd);
        assert_eq!(
            format!("{};{};{};{}", p.id, fbits(p.xd), fbits(p.yd), fbits(p.zd)),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "removeentity_read");
        assert_eq!(
            RemoveEntityPacket::read(&mut rd).entity_id.to_string(),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "takeitementity_read");
        let p = TakeItemEntityPacket::read(&mut rd);
        assert_eq!(format!("{};{}", p.item_id, p.player_id), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "hurtarmor_read");
        assert_eq!(HurtArmorPacket::read(&mut rd).dmg.to_string(), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "sethealth_read");
        assert_eq!(SetHealthPacket::read(&mut rd).health.to_string(), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "setspawnposition_read");
        let p = SetSpawnPositionPacket::read(&mut rd);
        assert_eq!(format!("{};{};{}", p.x, p.z, p.y), expect);
        assert_eq!(p.entity_id, 0, "entityId 不参与序列化");
    }
    {
        let (mut rd, expect) = read_stream(&json, "respawn_read");
        let p = RespawnPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{}",
                p.entity_id,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z)
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "levelevent_read");
        let p = LevelEventPacket::read(&mut rd);
        assert_eq!(
            format!("{};{};{};{};{}", p.event_id, p.x, p.y, p.z, p.data),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "tileevent_read");
        let p = TileEventPacket::read(&mut rd);
        assert_eq!(format!("{};{};{};{};{}", p.x, p.y, p.z, p.b0, p.b1), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "entityevent_read");
        let p = EntityEventPacket::read(&mut rd);
        assert_eq!(format!("{};{}", p.entity_id, p.event_id), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "explode_read");
        let p = ExplodePacket::read(&mut rd);
        let mut s = format!(
            "{};{};{};{};{}",
            fbits(p.x),
            fbits(p.y),
            fbits(p.z),
            fbits(p.r),
            p.to_blow.len()
        );
        for tp in &p.to_blow {
            s.push_str(&format!(";{};{};{}", tp.x, tp.y, tp.z));
        }
        assert_eq!(s, expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "adventuresettings_read");
        assert_eq!(
            AdventureSettingsPacket::read(&mut rd).flags.to_string(),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "signupdate_read");
        let p = SignUpdatePacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{}",
                p.x, p.y, p.z, p.lines[0], p.lines[1], p.lines[2], p.lines[3]
            ),
            expect
        );
        // 行超长被截到 MAX_LINE_LENGTH(15)
        assert_eq!(p.lines[3].len(), 15);
    }
}
