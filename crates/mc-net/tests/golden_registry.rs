//! 包工厂注册表对拍（PORT-NET-007，L0）。
//!
//! golden 由 `make_registry_cases()` 复刻源 `network/Packet.cpp:12-173` 的
//! `MinecraftPackets::createPacket` switch 表生成（49 个注册项 + 未注册 id 列表）。

use mc_net::packet::{create_packet, Packet, ID_USER_PACKET_ENUM};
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

fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

fn variant_name(p: &Packet) -> &'static str {
    match p {
        Packet::Login(_) => "LoginPacket",
        Packet::LoginStatus(_) => "LoginStatusPacket",
        Packet::Ready(_) => "ReadyPacket",
        Packet::Message(_) => "MessagePacket",
        Packet::SetTime(_) => "SetTimePacket",
        Packet::StartGame(_) => "StartGamePacket",
        Packet::AddMob(_) => "AddMobPacket",
        Packet::AddPlayer(_) => "AddPlayerPacket",
        Packet::RemovePlayer(_) => "RemovePlayerPacket",
        Packet::AddEntity(_) => "AddEntityPacket",
        Packet::RemoveEntity(_) => "RemoveEntityPacket",
        Packet::AddItemEntity(_) => "AddItemEntityPacket",
        Packet::TakeItemEntity(_) => "TakeItemEntityPacket",
        Packet::MoveEntity(_) => "MoveEntityPacket",
        Packet::MoveEntityPosRot(_) => "MoveEntityPacket_PosRot",
        Packet::MovePlayer(_) => "MovePlayerPacket",
        Packet::PlaceBlock(_) => "PlaceBlockPacket",
        Packet::RemoveBlock(_) => "RemoveBlockPacket",
        Packet::UpdateBlock(_) => "UpdateBlockPacket",
        Packet::AddPainting(_) => "AddPaintingPacket",
        Packet::Explode(_) => "ExplodePacket",
        Packet::LevelEvent(_) => "LevelEventPacket",
        Packet::TileEvent(_) => "TileEventPacket",
        Packet::EntityEvent(_) => "EntityEventPacket",
        Packet::RequestChunk(_) => "RequestChunkPacket",
        Packet::ChunkData(_) => "ChunkDataPacket",
        Packet::PlayerEquipment(_) => "PlayerEquipmentPacket",
        Packet::PlayerArmorEquipment(_) => "PlayerArmorEquipmentPacket",
        Packet::Interact(_) => "InteractPacket",
        Packet::UseItem(_) => "UseItemPacket",
        Packet::PlayerAction(_) => "PlayerActionPacket",
        Packet::HurtArmor(_) => "HurtArmorPacket",
        Packet::SetEntityData(_) => "SetEntityDataPacket",
        Packet::SetEntityMotion(_) => "SetEntityMotionPacket",
        Packet::SetHealth(_) => "SetHealthPacket",
        Packet::SetSpawnPosition(_) => "SetSpawnPositionPacket",
        Packet::Animate(_) => "AnimatePacket",
        Packet::Respawn(_) => "RespawnPacket",
        Packet::SendInventory(_) => "SendInventoryPacket",
        Packet::DropItem(_) => "DropItemPacket",
        Packet::ContainerOpen(_) => "ContainerOpenPacket",
        Packet::ContainerClose(_) => "ContainerClosePacket",
        Packet::ContainerSetSlot(_) => "ContainerSetSlotPacket",
        Packet::ContainerSetData(_) => "ContainerSetDataPacket",
        Packet::ContainerSetContent(_) => "ContainerSetContentPacket",
        Packet::ContainerAck(_) => "ContainerAckPacket",
        Packet::Chat(_) => "ChatPacket",
        Packet::SignUpdate(_) => "SignUpdatePacket",
        Packet::AdventureSettings(_) => "AdventureSettingsPacket",
    }
}

#[test]
fn golden_registry_matches_cpp() {
    let json = read_golden("net/registry_cases.json");

    let mut registered_ids: Vec<u8> = Vec::new();
    let lines = case_lines(&json, "registry");
    assert_eq!(lines.len(), 49, "源 createPacket 注册项数量");
    for line in &lines {
        let args = sfield(line, "args");
        let (id_str, class_name) = args.split_once('|').expect("args 需为 id|Class");
        let id: u8 = id_str.parse().expect("id");
        let p = create_packet(id).unwrap_or_else(|| panic!("id {id} 应注册"));
        assert_eq!(variant_name(&p), class_name, "id {id}");
        assert_eq!(p.wire_id(), id, "wire_id 反推");
        assert_eq!(
            p.kind(),
            id - ID_USER_PACKET_ENUM,
            "kind = id - ID_USER_PACKET_ENUM"
        );
        registered_ids.push(id);
    }
    registered_ids.sort_unstable();
    assert_eq!(registered_ids.len(), 49);

    // golden 的未注册 id 列表
    let unreg_lines = case_lines(&json, "unregistered");
    assert_eq!(unreg_lines.len(), 1);
    let unreg_args = sfield(unreg_lines[0], "args");
    let mut unregistered_ids: Vec<u8> = unreg_args
        .split(',')
        .map(|s| s.parse().expect("id"))
        .collect();
    assert_eq!(unregistered_ids.len(), 6);
    for &id in &unregistered_ids {
        assert!(create_packet(id).is_none(), "id {id} 不应注册");
    }
    unregistered_ids.sort_unstable();

    // END_ID(54) → 129+54=183 在 0..=53 的用户包 id 域之外，也返回 None
    assert!(unregistered_ids.contains(&(ID_USER_PACKET_ENUM + 54)));

    // 129..=182 全部被恰好覆盖一次
    let in_range: Vec<u8> = unregistered_ids
        .iter()
        .copied()
        .filter(|&id| id <= ID_USER_PACKET_ENUM + 53)
        .collect();
    assert_eq!(in_range.len(), 5);
    let mut all: Vec<u8> = registered_ids
        .iter()
        .chain(in_range.iter())
        .copied()
        .collect();
    all.sort_unstable();
    assert_eq!(
        all,
        (ID_USER_PACKET_ENUM..=ID_USER_PACKET_ENUM + 53).collect::<Vec<u8>>(),
        "129..=182 应恰好被注册表 + 未注册表覆盖"
    );

    // 越界 id 一律 None
    for id in 0..ID_USER_PACKET_ENUM {
        assert!(create_packet(id).is_none(), "id {id} < 129 不应注册");
    }
    for id in (ID_USER_PACKET_ENUM + 54)..=255 {
        assert!(create_packet(id).is_none(), "id {id} > 182 不应注册");
    }
}
