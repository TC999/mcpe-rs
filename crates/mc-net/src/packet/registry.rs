//! 包工厂 `MinecraftPackets::createPacket` 与统一 `Packet` 分发（源 `network/Packet.cpp:12-173`；
//! PORT-NET-007）。
//!
//! 源 `createPacket(int id)` 按 `id - ID_USER_PACKET_ENUM` 分派，返回 `new XxxPacket()`；
//! 未知 id 或被注释掉的项返回 `NULL`。本实现返回 `Option<Packet>`，`None` 对应 `NULL`。
//!
//! 源分派表中**没有**以下项（`id - ID_USER_PACKET_ENUM`）：
//! 0 `PACKET_KEEPALIVE`、10 `PACKET_TELEPORTENTITY`（Packet.cpp:62-64 注释掉）、
//! 16 `PACKET_MOVEENTITY_POS`、17 `PACKET_MOVEENTITY_ROT`、35 `PACKET_UPDATEARMOR`、
//! 54 `PACKET_END_ID`。

use super::*;
use crate::net_event_callback::NetEventCallback;

/// 源 `Packet*` 的统一 Rust 载体（所有 `network/packet/*.h` 类的枚举包装）。
#[derive(Debug, Clone, PartialEq)]
pub enum Packet {
    Login(LoginPacket),
    LoginStatus(LoginStatusPacket),
    Ready(ReadyPacket),
    Message(MessagePacket),
    SetTime(SetTimePacket),
    StartGame(StartGamePacket),
    AddMob(AddMobPacket),
    AddPlayer(AddPlayerPacket),
    RemovePlayer(RemovePlayerPacket),
    AddEntity(AddEntityPacket),
    RemoveEntity(RemoveEntityPacket),
    AddItemEntity(AddItemEntityPacket),
    TakeItemEntity(TakeItemEntityPacket),
    MoveEntity(MoveEntityPacket),
    MoveEntityPosRot(MoveEntityPacketPosRot),
    MovePlayer(MovePlayerPacket),
    PlaceBlock(PlaceBlockPacket),
    RemoveBlock(RemoveBlockPacket),
    UpdateBlock(UpdateBlockPacket),
    AddPainting(AddPaintingPacket),
    Explode(ExplodePacket),
    LevelEvent(LevelEventPacket),
    TileEvent(TileEventPacket),
    EntityEvent(EntityEventPacket),
    RequestChunk(RequestChunkPacket),
    ChunkData(ChunkDataPacket),
    PlayerEquipment(PlayerEquipmentPacket),
    PlayerArmorEquipment(PlayerArmorEquipmentPacket),
    Interact(InteractPacket),
    UseItem(UseItemPacket),
    PlayerAction(PlayerActionPacket),
    HurtArmor(HurtArmorPacket),
    SetEntityData(SetEntityDataPacket),
    SetEntityMotion(SetEntityMotionPacket),
    SetHealth(SetHealthPacket),
    SetSpawnPosition(SetSpawnPositionPacket),
    Animate(AnimatePacket),
    Respawn(RespawnPacket),
    SendInventory(SendInventoryPacket),
    DropItem(DropItemPacket),
    ContainerOpen(ContainerOpenPacket),
    ContainerClose(ContainerClosePacket),
    ContainerSetSlot(ContainerSetSlotPacket),
    ContainerSetData(ContainerSetDataPacket),
    ContainerSetContent(ContainerSetContentPacket),
    ContainerAck(ContainerAckPacket),
    Chat(ChatPacket),
    SignUpdate(SignUpdatePacket),
    AdventureSettings(AdventureSettingsPacket),
}

impl Packet {
    /// 源分派所需的用户包 id（`PACKET_X`，不含 129）。
    pub fn kind(&self) -> u8 {
        match self {
            Packet::Login(_) => packet_id::LOGIN,
            Packet::LoginStatus(_) => packet_id::LOGINSTATUS,
            Packet::Ready(_) => packet_id::READY,
            Packet::Message(_) => packet_id::MESSAGE,
            Packet::SetTime(_) => packet_id::SETTIME,
            Packet::StartGame(_) => packet_id::STARTGAME,
            Packet::AddMob(_) => packet_id::ADDMOB,
            Packet::AddPlayer(_) => packet_id::ADDPLAYER,
            Packet::RemovePlayer(_) => packet_id::REMOVEPLAYER,
            Packet::AddEntity(_) => packet_id::ADDENTITY,
            Packet::RemoveEntity(_) => packet_id::REMOVEENTITY,
            Packet::AddItemEntity(_) => packet_id::ADDITEMENTITY,
            Packet::TakeItemEntity(_) => packet_id::TAKEITEMENTITY,
            Packet::MoveEntity(_) => packet_id::MOVEENTITY,
            Packet::MoveEntityPosRot(_) => packet_id::MOVEENTITY_POSROT,
            Packet::MovePlayer(_) => packet_id::MOVEPLAYER,
            Packet::PlaceBlock(_) => packet_id::PLACEBLOCK,
            Packet::RemoveBlock(_) => packet_id::REMOVEBLOCK,
            Packet::UpdateBlock(_) => packet_id::UPDATEBLOCK,
            Packet::AddPainting(_) => packet_id::ADDPAINTING,
            Packet::Explode(_) => packet_id::EXPLODE,
            Packet::LevelEvent(_) => packet_id::LEVELEVENT,
            Packet::TileEvent(_) => packet_id::TILEEVENT,
            Packet::EntityEvent(_) => packet_id::ENTITYEVENT,
            Packet::RequestChunk(_) => packet_id::REQUESTCHUNK,
            Packet::ChunkData(_) => packet_id::CHUNKDATA,
            Packet::PlayerEquipment(_) => packet_id::PLAYEREQUIPMENT,
            Packet::PlayerArmorEquipment(_) => packet_id::PLAYERARMOREQUIPMENT,
            Packet::Interact(_) => packet_id::INTERACT,
            Packet::UseItem(_) => packet_id::USEITEM,
            Packet::PlayerAction(_) => packet_id::PLAYERACTION,
            Packet::HurtArmor(_) => packet_id::HURTARMOR,
            Packet::SetEntityData(_) => packet_id::SETENTITYDATA,
            Packet::SetEntityMotion(_) => packet_id::SETENTITYMOTION,
            Packet::SetHealth(_) => packet_id::SETHEALTH,
            Packet::SetSpawnPosition(_) => packet_id::SETSPAWNPOSITION,
            Packet::Animate(_) => packet_id::ANIMATE,
            Packet::Respawn(_) => packet_id::RESPAWN,
            Packet::SendInventory(_) => packet_id::SENDINVENTORY,
            Packet::DropItem(_) => packet_id::DROPITEM,
            Packet::ContainerOpen(_) => packet_id::CONTAINEROPEN,
            Packet::ContainerClose(_) => packet_id::CONTAINERCLOSE,
            Packet::ContainerSetSlot(_) => packet_id::CONTAINERSETSLOT,
            Packet::ContainerSetData(_) => packet_id::CONTAINERSETDATA,
            Packet::ContainerSetContent(_) => packet_id::CONTAINERSETCONTENT,
            Packet::ContainerAck(_) => packet_id::CONTAINERACK,
            Packet::Chat(_) => packet_id::CHAT,
            Packet::SignUpdate(_) => packet_id::SIGNUPDATE,
            Packet::AdventureSettings(_) => packet_id::ADVENTURESETTINGS,
        }
    }

    /// 线上包 id = `ID_USER_PACKET_ENUM + PACKET_X`。
    pub fn wire_id(&self) -> u8 {
        ID_USER_PACKET_ENUM + self.kind()
    }

    /// 源 `packet->write(bitStream)`：按变体写完整包（含首字节 id）。
    pub fn write(&self, bs: &mut BitStream) {
        match self {
            Packet::Login(p) => p.write(bs),
            Packet::LoginStatus(p) => p.write(bs),
            Packet::Ready(p) => p.write(bs),
            Packet::Message(p) => p.write(bs),
            Packet::SetTime(p) => p.write(bs),
            Packet::StartGame(p) => p.write(bs),
            Packet::AddMob(p) => p.write(bs),
            Packet::AddPlayer(p) => p.write(bs),
            Packet::RemovePlayer(p) => p.write(bs),
            Packet::AddEntity(p) => p.write(bs),
            Packet::RemoveEntity(p) => p.write(bs),
            Packet::AddItemEntity(p) => p.write(bs),
            Packet::TakeItemEntity(p) => p.write(bs),
            Packet::MoveEntity(p) => p.write(bs),
            Packet::MoveEntityPosRot(p) => p.write(bs),
            Packet::MovePlayer(p) => p.write(bs),
            Packet::PlaceBlock(p) => p.write(bs),
            Packet::RemoveBlock(p) => p.write(bs),
            Packet::UpdateBlock(p) => p.write(bs),
            Packet::AddPainting(p) => p.write(bs),
            Packet::Explode(p) => p.write(bs),
            Packet::LevelEvent(p) => p.write(bs),
            Packet::TileEvent(p) => p.write(bs),
            Packet::EntityEvent(p) => p.write(bs),
            Packet::RequestChunk(p) => p.write(bs),
            Packet::ChunkData(p) => p.write(bs),
            Packet::PlayerEquipment(p) => p.write(bs),
            Packet::PlayerArmorEquipment(p) => p.write(bs),
            Packet::Interact(p) => p.write(bs),
            Packet::UseItem(p) => p.write(bs),
            Packet::PlayerAction(p) => p.write(bs),
            Packet::HurtArmor(p) => p.write(bs),
            Packet::SetEntityData(p) => p.write(bs),
            Packet::SetEntityMotion(p) => p.write(bs),
            Packet::SetHealth(p) => p.write(bs),
            Packet::SetSpawnPosition(p) => p.write(bs),
            Packet::Animate(p) => p.write(bs),
            Packet::Respawn(p) => p.write(bs),
            Packet::SendInventory(p) => p.write(bs),
            Packet::DropItem(p) => p.write(bs),
            Packet::ContainerOpen(p) => p.write(bs),
            Packet::ContainerClose(p) => p.write(bs),
            Packet::ContainerSetSlot(p) => p.write(bs),
            Packet::ContainerSetData(p) => p.write(bs),
            Packet::ContainerSetContent(p) => p.write(bs),
            Packet::ContainerAck(p) => p.write(bs),
            Packet::Chat(p) => p.write(bs),
            Packet::SignUpdate(p) => p.write(bs),
            Packet::AdventureSettings(p) => p.write(bs),
        }
    }

    /// 源 `packet->read(bitStream)`：按变体读字段（流已剥去首字节 id）。
    pub fn read(&mut self, bs: &mut BitStream) {
        let next = match self {
            Packet::Login(_) => Packet::Login(LoginPacket::read(bs)),
            Packet::LoginStatus(_) => Packet::LoginStatus(LoginStatusPacket::read(bs)),
            Packet::Ready(_) => Packet::Ready(ReadyPacket::read(bs)),
            Packet::Message(_) => Packet::Message(MessagePacket::read(bs)),
            Packet::SetTime(_) => Packet::SetTime(SetTimePacket::read(bs)),
            Packet::StartGame(_) => Packet::StartGame(StartGamePacket::read(bs)),
            Packet::AddMob(_) => Packet::AddMob(AddMobPacket::read(bs)),
            Packet::AddPlayer(_) => Packet::AddPlayer(AddPlayerPacket::read(bs)),
            Packet::RemovePlayer(_) => Packet::RemovePlayer(RemovePlayerPacket::read(bs)),
            Packet::AddEntity(_) => Packet::AddEntity(AddEntityPacket::read(bs)),
            Packet::RemoveEntity(_) => Packet::RemoveEntity(RemoveEntityPacket::read(bs)),
            Packet::AddItemEntity(_) => Packet::AddItemEntity(AddItemEntityPacket::read(bs)),
            Packet::TakeItemEntity(_) => Packet::TakeItemEntity(TakeItemEntityPacket::read(bs)),
            Packet::MoveEntity(_) => Packet::MoveEntity(MoveEntityPacket::read(bs)),
            Packet::MoveEntityPosRot(_) => {
                Packet::MoveEntityPosRot(MoveEntityPacketPosRot::read(bs))
            }
            Packet::MovePlayer(_) => Packet::MovePlayer(MovePlayerPacket::read(bs)),
            Packet::PlaceBlock(_) => Packet::PlaceBlock(PlaceBlockPacket::read(bs)),
            Packet::RemoveBlock(_) => Packet::RemoveBlock(RemoveBlockPacket::read(bs)),
            Packet::UpdateBlock(_) => Packet::UpdateBlock(UpdateBlockPacket::read(bs)),
            Packet::AddPainting(_) => Packet::AddPainting(AddPaintingPacket::read(bs)),
            Packet::Explode(_) => Packet::Explode(ExplodePacket::read(bs)),
            Packet::LevelEvent(_) => Packet::LevelEvent(LevelEventPacket::read(bs)),
            Packet::TileEvent(_) => Packet::TileEvent(TileEventPacket::read(bs)),
            Packet::EntityEvent(_) => Packet::EntityEvent(EntityEventPacket::read(bs)),
            Packet::RequestChunk(_) => Packet::RequestChunk(RequestChunkPacket::read(bs)),
            Packet::ChunkData(_) => Packet::ChunkData(ChunkDataPacket::read(bs)),
            Packet::PlayerEquipment(_) => Packet::PlayerEquipment(PlayerEquipmentPacket::read(bs)),
            Packet::PlayerArmorEquipment(_) => {
                Packet::PlayerArmorEquipment(PlayerArmorEquipmentPacket::read(bs))
            }
            Packet::Interact(_) => Packet::Interact(InteractPacket::read(bs)),
            Packet::UseItem(_) => Packet::UseItem(UseItemPacket::read(bs)),
            Packet::PlayerAction(_) => Packet::PlayerAction(PlayerActionPacket::read(bs)),
            Packet::HurtArmor(_) => Packet::HurtArmor(HurtArmorPacket::read(bs)),
            Packet::SetEntityData(_) => Packet::SetEntityData(SetEntityDataPacket::read(bs)),
            Packet::SetEntityMotion(_) => Packet::SetEntityMotion(SetEntityMotionPacket::read(bs)),
            Packet::SetHealth(_) => Packet::SetHealth(SetHealthPacket::read(bs)),
            Packet::SetSpawnPosition(_) => {
                Packet::SetSpawnPosition(SetSpawnPositionPacket::read(bs))
            }
            Packet::Animate(_) => Packet::Animate(AnimatePacket::read(bs)),
            Packet::Respawn(_) => Packet::Respawn(RespawnPacket::read(bs)),
            Packet::SendInventory(_) => Packet::SendInventory(SendInventoryPacket::read(bs)),
            Packet::DropItem(_) => Packet::DropItem(DropItemPacket::read(bs)),
            Packet::ContainerOpen(_) => Packet::ContainerOpen(ContainerOpenPacket::read(bs)),
            Packet::ContainerClose(_) => Packet::ContainerClose(ContainerClosePacket::read(bs)),
            Packet::ContainerSetSlot(_) => {
                Packet::ContainerSetSlot(ContainerSetSlotPacket::read(bs))
            }
            Packet::ContainerSetData(_) => {
                Packet::ContainerSetData(ContainerSetDataPacket::read(bs))
            }
            Packet::ContainerSetContent(_) => {
                Packet::ContainerSetContent(ContainerSetContentPacket::read(bs))
            }
            Packet::ContainerAck(_) => Packet::ContainerAck(ContainerAckPacket::read(bs)),
            Packet::Chat(_) => Packet::Chat(ChatPacket::read(bs)),
            Packet::SignUpdate(_) => Packet::SignUpdate(SignUpdatePacket::read(bs)),
            Packet::AdventureSettings(_) => {
                Packet::AdventureSettings(AdventureSettingsPacket::read(bs))
            }
        };
        *self = next;
    }

    /// 源 `packet->handle(source, callback)`：按变体调用 `NetEventCallback` 对应方法。
    ///
    /// `MoveEntityPacket_PosRot` 继承基类 `handle`（MoveEntityPacket.h:20-23），
    /// 按基类 `MoveEntityPacket` 传给回调。
    pub fn handle(&self, source: u64, callback: &mut dyn NetEventCallback) {
        match self {
            Packet::Login(p) => callback.handle_login(source, p),
            Packet::LoginStatus(p) => callback.handle_login_status(source, p),
            Packet::Ready(p) => callback.handle_ready(source, p),
            Packet::Message(p) => callback.handle_message(source, p),
            Packet::SetTime(p) => callback.handle_set_time(source, p),
            Packet::StartGame(p) => callback.handle_start_game(source, p),
            Packet::AddMob(p) => callback.handle_add_mob(source, p),
            Packet::AddPlayer(p) => callback.handle_add_player(source, p),
            Packet::RemovePlayer(p) => callback.handle_remove_player(source, p),
            Packet::AddEntity(p) => callback.handle_add_entity(source, p),
            Packet::RemoveEntity(p) => callback.handle_remove_entity(source, p),
            Packet::AddItemEntity(p) => callback.handle_add_item_entity(source, p),
            Packet::TakeItemEntity(p) => callback.handle_take_item_entity(source, p),
            Packet::MoveEntity(p) => callback.handle_move_entity(source, p),
            Packet::MoveEntityPosRot(p) => {
                let base = MoveEntityPacket {
                    entity_id: p.entity_id,
                    x: p.x,
                    y: p.y,
                    z: p.z,
                    x_rot: p.x_rot,
                    y_rot: p.y_rot,
                    has_rot: p.has_rot,
                };
                callback.handle_move_entity(source, &base);
            }
            Packet::MovePlayer(p) => callback.handle_move_player(source, p),
            Packet::PlaceBlock(p) => callback.handle_place_block(source, p),
            Packet::RemoveBlock(p) => callback.handle_remove_block(source, p),
            Packet::UpdateBlock(p) => callback.handle_update_block(source, p),
            Packet::AddPainting(p) => callback.handle_add_painting(source, p),
            Packet::Explode(p) => callback.handle_explode(source, p),
            Packet::LevelEvent(p) => callback.handle_level_event(source, p),
            Packet::TileEvent(p) => callback.handle_tile_event(source, p),
            Packet::EntityEvent(p) => callback.handle_entity_event(source, p),
            Packet::RequestChunk(p) => callback.handle_request_chunk(source, p),
            Packet::ChunkData(p) => callback.handle_chunk_data(source, p),
            Packet::PlayerEquipment(p) => callback.handle_player_equipment(source, p),
            Packet::PlayerArmorEquipment(p) => callback.handle_player_armor_equipment(source, p),
            Packet::Interact(p) => callback.handle_interact(source, p),
            Packet::UseItem(p) => callback.handle_use_item(source, p),
            Packet::PlayerAction(p) => callback.handle_player_action(source, p),
            Packet::HurtArmor(p) => callback.handle_hurt_armor(source, p),
            Packet::SetEntityData(p) => callback.handle_set_entity_data(source, p),
            Packet::SetEntityMotion(p) => callback.handle_set_entity_motion(source, p),
            Packet::SetHealth(p) => callback.handle_set_health(source, p),
            Packet::SetSpawnPosition(p) => callback.handle_set_spawn_position(source, p),
            Packet::Animate(p) => callback.handle_animate(source, p),
            Packet::Respawn(p) => callback.handle_respawn(source, p),
            Packet::SendInventory(p) => callback.handle_send_inventory(source, p),
            Packet::DropItem(p) => callback.handle_drop_item(source, p),
            Packet::ContainerOpen(p) => callback.handle_container_open(source, p),
            Packet::ContainerClose(p) => callback.handle_container_close(source, p),
            Packet::ContainerSetSlot(p) => callback.handle_container_set_slot(source, p),
            Packet::ContainerSetData(p) => callback.handle_container_set_data(source, p),
            Packet::ContainerSetContent(p) => callback.handle_container_set_content(source, p),
            Packet::ContainerAck(p) => callback.handle_container_ack(source, p),
            Packet::Chat(p) => callback.handle_chat(source, p),
            Packet::SignUpdate(p) => callback.handle_sign_update(source, p),
            Packet::AdventureSettings(p) => callback.handle_adventure_settings(source, p),
        }
    }
}

/// 源 `MinecraftPackets::createPacket(int id)`（Packet.cpp:12-173）。
///
/// `id` 是线上包 id（含 `ID_USER_PACKET_ENUM`）；`None` 对应源 `NULL`。
pub fn create_packet(id: u8) -> Option<Packet> {
    let user_id = id.checked_sub(ID_USER_PACKET_ENUM)?;
    let p = match user_id {
        packet_id::LOGIN => Packet::Login(LoginPacket::default()),
        packet_id::LOGINSTATUS => Packet::LoginStatus(LoginStatusPacket::default()),
        packet_id::READY => Packet::Ready(ReadyPacket::default()),
        packet_id::SETTIME => Packet::SetTime(SetTimePacket::default()),
        packet_id::MESSAGE => Packet::Message(MessagePacket::default()),
        packet_id::STARTGAME => Packet::StartGame(StartGamePacket::default()),
        packet_id::ADDENTITY => Packet::AddEntity(AddEntityPacket::default()),
        packet_id::ADDITEMENTITY => Packet::AddItemEntity(AddItemEntityPacket::default()),
        packet_id::TAKEITEMENTITY => Packet::TakeItemEntity(TakeItemEntityPacket::default()),
        packet_id::ADDMOB => Packet::AddMob(AddMobPacket::default()),
        packet_id::ADDPLAYER => Packet::AddPlayer(AddPlayerPacket::default()),
        packet_id::REMOVEPLAYER => Packet::RemovePlayer(RemovePlayerPacket::default()),
        packet_id::MOVEENTITY => Packet::MoveEntity(MoveEntityPacket::default()),
        packet_id::MOVEENTITY_POSROT => Packet::MoveEntityPosRot(MoveEntityPacketPosRot::default()),
        packet_id::MOVEPLAYER => Packet::MovePlayer(MovePlayerPacket::default()),
        packet_id::RESPAWN => Packet::Respawn(RespawnPacket::default()),
        packet_id::REMOVEENTITY => Packet::RemoveEntity(RemoveEntityPacket::default()),
        packet_id::PLACEBLOCK => Packet::PlaceBlock(PlaceBlockPacket::default()),
        packet_id::REMOVEBLOCK => Packet::RemoveBlock(RemoveBlockPacket::default()),
        packet_id::UPDATEBLOCK => Packet::UpdateBlock(UpdateBlockPacket::default()),
        packet_id::EXPLODE => Packet::Explode(ExplodePacket::default()),
        packet_id::LEVELEVENT => Packet::LevelEvent(LevelEventPacket::default()),
        packet_id::TILEEVENT => Packet::TileEvent(TileEventPacket::default()),
        packet_id::ENTITYEVENT => Packet::EntityEvent(EntityEventPacket::default()),
        packet_id::REQUESTCHUNK => Packet::RequestChunk(RequestChunkPacket::default()),
        packet_id::CHUNKDATA => Packet::ChunkData(ChunkDataPacket::default()),
        packet_id::PLAYEREQUIPMENT => Packet::PlayerEquipment(PlayerEquipmentPacket::default()),
        packet_id::PLAYERARMOREQUIPMENT => {
            Packet::PlayerArmorEquipment(PlayerArmorEquipmentPacket::default())
        }
        packet_id::INTERACT => Packet::Interact(InteractPacket::default()),
        packet_id::USEITEM => Packet::UseItem(UseItemPacket::default()),
        packet_id::PLAYERACTION => Packet::PlayerAction(PlayerActionPacket::default()),
        packet_id::HURTARMOR => Packet::HurtArmor(HurtArmorPacket::default()),
        packet_id::SETENTITYDATA => Packet::SetEntityData(SetEntityDataPacket::default()),
        packet_id::SETENTITYMOTION => Packet::SetEntityMotion(SetEntityMotionPacket::default()),
        packet_id::SETHEALTH => Packet::SetHealth(SetHealthPacket::default()),
        packet_id::SETSPAWNPOSITION => Packet::SetSpawnPosition(SetSpawnPositionPacket::default()),
        packet_id::ANIMATE => Packet::Animate(AnimatePacket::default()),
        packet_id::SENDINVENTORY => Packet::SendInventory(SendInventoryPacket::default()),
        packet_id::DROPITEM => Packet::DropItem(DropItemPacket::default()),
        packet_id::CONTAINERACK => Packet::ContainerAck(ContainerAckPacket::default()),
        packet_id::CONTAINEROPEN => Packet::ContainerOpen(ContainerOpenPacket::default()),
        packet_id::CONTAINERCLOSE => Packet::ContainerClose(ContainerClosePacket::default()),
        packet_id::CONTAINERSETDATA => Packet::ContainerSetData(ContainerSetDataPacket::default()),
        packet_id::CONTAINERSETSLOT => Packet::ContainerSetSlot(ContainerSetSlotPacket::default()),
        packet_id::CONTAINERSETCONTENT => {
            Packet::ContainerSetContent(ContainerSetContentPacket::default())
        }
        packet_id::CHAT => Packet::Chat(ChatPacket::default()),
        packet_id::SIGNUPDATE => Packet::SignUpdate(SignUpdatePacket::default()),
        packet_id::ADDPAINTING => Packet::AddPainting(AddPaintingPacket::default()),
        packet_id::ADVENTURESETTINGS => {
            Packet::AdventureSettings(AdventureSettingsPacket::default())
        }
        _ => return None,
    };
    Some(p)
}

/// 源 `createPacket(id)` + `packet->read(bitStream)` 的组合（流已剥去首字节 id）。
pub fn create_and_read(id: u8, bs: &mut BitStream) -> Option<Packet> {
    let mut p = create_packet(id)?;
    p.read(bs);
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::packet_id::*;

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
    fn create_packet_matches_source_table() {
        // 49 个注册项（源 Packet.cpp:12-173）
        let registered: &[(u8, &str)] = &[
            (LOGIN, "LoginPacket"),
            (LOGINSTATUS, "LoginStatusPacket"),
            (READY, "ReadyPacket"),
            (SETTIME, "SetTimePacket"),
            (MESSAGE, "MessagePacket"),
            (STARTGAME, "StartGamePacket"),
            (ADDENTITY, "AddEntityPacket"),
            (ADDITEMENTITY, "AddItemEntityPacket"),
            (TAKEITEMENTITY, "TakeItemEntityPacket"),
            (ADDMOB, "AddMobPacket"),
            (ADDPLAYER, "AddPlayerPacket"),
            (REMOVEPLAYER, "RemovePlayerPacket"),
            (MOVEENTITY, "MoveEntityPacket"),
            (MOVEENTITY_POSROT, "MoveEntityPacket_PosRot"),
            (MOVEPLAYER, "MovePlayerPacket"),
            (RESPAWN, "RespawnPacket"),
            (REMOVEENTITY, "RemoveEntityPacket"),
            (PLACEBLOCK, "PlaceBlockPacket"),
            (REMOVEBLOCK, "RemoveBlockPacket"),
            (UPDATEBLOCK, "UpdateBlockPacket"),
            (EXPLODE, "ExplodePacket"),
            (LEVELEVENT, "LevelEventPacket"),
            (TILEEVENT, "TileEventPacket"),
            (ENTITYEVENT, "EntityEventPacket"),
            (REQUESTCHUNK, "RequestChunkPacket"),
            (CHUNKDATA, "ChunkDataPacket"),
            (PLAYEREQUIPMENT, "PlayerEquipmentPacket"),
            (PLAYERARMOREQUIPMENT, "PlayerArmorEquipmentPacket"),
            (INTERACT, "InteractPacket"),
            (USEITEM, "UseItemPacket"),
            (PLAYERACTION, "PlayerActionPacket"),
            (HURTARMOR, "HurtArmorPacket"),
            (SETENTITYDATA, "SetEntityDataPacket"),
            (SETENTITYMOTION, "SetEntityMotionPacket"),
            (SETHEALTH, "SetHealthPacket"),
            (SETSPAWNPOSITION, "SetSpawnPositionPacket"),
            (ANIMATE, "AnimatePacket"),
            (SENDINVENTORY, "SendInventoryPacket"),
            (DROPITEM, "DropItemPacket"),
            (CONTAINERACK, "ContainerAckPacket"),
            (CONTAINEROPEN, "ContainerOpenPacket"),
            (CONTAINERCLOSE, "ContainerClosePacket"),
            (CONTAINERSETDATA, "ContainerSetDataPacket"),
            (CONTAINERSETSLOT, "ContainerSetSlotPacket"),
            (CONTAINERSETCONTENT, "ContainerSetContentPacket"),
            (CHAT, "ChatPacket"),
            (SIGNUPDATE, "SignUpdatePacket"),
            (ADDPAINTING, "AddPaintingPacket"),
            (ADVENTURESETTINGS, "AdventureSettingsPacket"),
        ];
        assert_eq!(registered.len(), 49);
        for (kind, name) in registered {
            let p = create_packet(ID_USER_PACKET_ENUM + kind).expect("应创建");
            assert_eq!(variant_name(&p), *name);
            assert_eq!(p.kind(), *kind);
            assert_eq!(p.wire_id(), ID_USER_PACKET_ENUM + kind);
        }
        // 源未注册：KEEPALIVE(0) / TELEPORTENTITY(10) / MOVEENTITY_POS(16) /
        // MOVEENTITY_ROT(17) / UPDATEARMOR(35) / END_ID(54)
        for kind in [0u8, 10, 16, 17, 35, 54] {
            assert!(
                create_packet(ID_USER_PACKET_ENUM + kind).is_none(),
                "kind {kind} 不应注册"
            );
        }
    }

    #[test]
    fn create_packet_rejects_below_base_and_overflow() {
        for id in 0..ID_USER_PACKET_ENUM {
            assert!(create_packet(id).is_none(), "id {id} 不应创建");
        }
        assert!(create_packet(255).is_none());
    }

    #[test]
    fn enum_write_read_roundtrip() {
        let p = Packet::Message(MessagePacket {
            message: "hello".to_string(),
        });
        let mut bs = BitStream::new();
        p.write(&mut bs);
        assert_eq!(bs.data()[0], ID_USER_PACKET_ENUM + packet_id::MESSAGE);
        let mut rd = BitStream::from_data(&bs.data()[1..]);
        let mut created = create_packet(bs.data()[0]).expect("create");
        created.read(&mut rd);
        assert_eq!(created, p);
    }
}
