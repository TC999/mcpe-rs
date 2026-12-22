//! 网络包 codec 第四批对拍（PORT-NET-006，L0 字节级）：容器/区块/启动/放置/使用物品/库存/传送。

use mc_net::bitstream::BitStream;
use mc_net::packet::*;
use mc_world::chunk::ChunkData;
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

fn items_text(items: &[ItemInstance]) -> String {
    items
        .iter()
        .map(|it| format!("{},{},{}", it.id, it.count, it.aux_value))
        .collect::<Vec<_>>()
        .join(";")
}

/// 与 golden 中 mchunk_sample() 相同的区块样本与 updateMap。
fn chunk_sample() -> (ChunkData, [u8; 256]) {
    let mut chunk = ChunkData::new();
    for i in 0..32768 {
        chunk.blocks[i] = ((i * 13 + 7) & 0xff) as u8;
    }
    for i in 0..16384 {
        chunk.data.data[i] = ((i * 5 + 3) & 0xff) as u8;
    }
    let mut update = [0u8; 256];
    update[0] = 2;
    update[1 | (2 << 4)] = 9;
    update[10 | (12 << 4)] = 0x80;
    (chunk, update)
}

#[test]
fn golden_packets_e_match_cpp() {
    let json = read_golden("net/packet_e_cases.json");

    // ---- 写 ----
    {
        let mut bs = BitStream::new();
        ContainerOpenPacket {
            container_id: 3,
            type_: 2,
            size: 27,
            title: "Chest".to_string(),
        }
        .write(&mut bs);
        check_write(&json, "containeropen_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        ContainerClosePacket { container_id: 3 }.write(&mut bs);
        check_write(&json, "containerclose_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        ContainerSetDataPacket {
            container_id: 2,
            id: 100,
            value: -5,
        }
        .write(&mut bs);
        check_write(&json, "containersetdata_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        ContainerSetSlotPacket {
            set_type: container_set_type::SET,
            container_id: 2,
            slot: 5,
            item: ItemInstance::new(256, 1, 3),
        }
        .write(&mut bs);
        check_write(&json, "containersetslot_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        ContainerSetContentPacket {
            container_id: 2,
            items: vec![ItemInstance::new(256, 1, 3), ItemInstance::new(257, 2, 0)],
        }
        .write(&mut bs);
        check_write(&json, "containersetcontent_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        ContainerAckPacket {
            container_id: 2,
            uid: 300,
            accepted: true,
        }
        .write(&mut bs);
        check_write(&json, "containerack_write", &bs);
    }
    {
        let (chunk, update) = chunk_sample();
        let mut bs = BitStream::new();
        ChunkDataPacket::from_chunk(10, -20, &chunk, &update).write(&mut bs);
        check_write(&json, "chunkdata_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        StartGamePacket {
            level_seed: -12345,
            level_generator_version: 1,
            game_type: 0,
            entity_id: 42,
            x: 1.5,
            y: 64.25,
            z: -3.75,
        }
        .write(&mut bs);
        check_write(&json, "startgame_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        PlaceBlockPacket {
            entity_id: 42,
            x: 10,
            z: -20,
            y: 64,
            facing: 1,
            block_id: 2,
            block_data: 3,
        }
        .write(&mut bs);
        check_write(&json, "placeblock_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        UseItemPacket {
            x: 10,
            y: 64,
            z: -20,
            face: 1,
            click_x: 1.5,
            click_y: 64.25,
            click_z: -3.75,
            entity_id: 42,
            item_id: 260,
            item_data: 3,
            item: ItemInstance::null(),
        }
        .write(&mut bs);
        check_write(&json, "useitem_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        SendInventoryPacket {
            entity_id: 42,
            extra: 1,
            num_items: 2,
            items: vec![
                ItemInstance::new(256, 1, 3),
                ItemInstance::new(0, 0, 0),
                ItemInstance::new(257, 2, 0),
                ItemInstance::new(258, 1, 1),
                ItemInstance::new(259, 1, 0),
                ItemInstance::new(260, 1, 0),
            ],
        }
        .write(&mut bs);
        check_write(&json, "sendinventory_write", &bs);
    }
    {
        let mut bs = BitStream::new();
        TeleportEntityPacket {
            id: 42,
            x: 1.5,
            y: 64.25,
            z: -3.75,
            x_rot: -45.0,
            y_rot: 90.0,
            cause: 1,
        }
        .write(&mut bs);
        check_write(&json, "teleportentity_write", &bs);
    }

    // ---- 读 ----
    {
        let (mut rd, expect) = read_stream(&json, "containeropen_read");
        let p = ContainerOpenPacket::read(&mut rd);
        assert_eq!(
            format!("{};{};{};{}", p.container_id, p.type_, p.size, p.title),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "containerclose_read");
        assert_eq!(
            ContainerClosePacket::read(&mut rd).container_id.to_string(),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "containersetdata_read");
        let p = ContainerSetDataPacket::read(&mut rd);
        assert_eq!(format!("{};{};{}", p.container_id, p.id, p.value), expect);
    }
    {
        let (mut rd, expect) = read_stream(&json, "containersetslot_read");
        let p = ContainerSetSlotPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{}",
                p.container_id, p.slot, p.item.id, p.item.count, p.item.aux_value
            ),
            expect
        );
        assert_eq!(p.set_type, 0, "setType 不参与序列化");
    }
    {
        let (mut rd, expect) = read_stream(&json, "containersetcontent_read");
        let p = ContainerSetContentPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{}",
                p.container_id,
                p.items.len(),
                items_text(&p.items)
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "containerack_read");
        let p = ContainerAckPacket::read(&mut rd);
        assert_eq!(
            format!("{};{};{}", p.container_id, p.uid, u8::from(p.accepted)),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "chunkdata_read");
        let p = ChunkDataPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{}",
                p.x,
                p.z,
                hex(p.chunk_data.data()),
                p.chunk_data.number_of_bits_used()
            ),
            expect
        );
        // 与 from_chunk 构造的字节一致
        let (chunk, update) = chunk_sample();
        let built = ChunkDataPacket::from_chunk(10, -20, &chunk, &update);
        assert_eq!(hex(built.chunk_data.data()), hex(p.chunk_data.data()));
    }
    {
        let (mut rd, expect) = read_stream(&json, "startgame_read");
        let p = StartGamePacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{}",
                p.level_seed,
                p.level_generator_version,
                p.game_type,
                p.entity_id,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z)
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "placeblock_read");
        let p = PlaceBlockPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{}",
                p.entity_id, p.x, p.z, p.y, p.facing, p.block_id, p.block_data
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "useitem_read");
        let p = UseItemPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{};{};{};{}",
                p.x,
                p.y,
                p.z,
                p.face,
                p.item_id,
                p.item_data,
                p.entity_id,
                fbits(p.click_x),
                fbits(p.click_y),
                fbits(p.click_z)
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "sendinventory_read");
        let p = SendInventoryPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{}",
                p.entity_id,
                p.extra,
                p.num_items,
                items_text(&p.items)
            ),
            expect
        );
    }
    {
        let (mut rd, expect) = read_stream(&json, "teleportentity_read");
        let p = TeleportEntityPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{}",
                p.id,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z),
                fbits(p.y_rot),
                fbits(p.x_rot),
                p.cause
            ),
            expect
        );
        // 源 TeleportEntityPacket::read 的 yRot 同样走 Rot_degreesToChar
        assert_eq!(p.y_rot, 45.0);
    }
}
