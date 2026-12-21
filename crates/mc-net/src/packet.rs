//! 网络包 codec 第一批（源 `network/Packet.h` / `network/Packet.cpp` /
//! `network/packet/*.h`；PORT-NET-002）。
//!
//! 约定（源 `RakNetInstance.cpp:177-233`）：
//! - 线上首个字节是 `ID_USER_PACKET_ENUM + PACKET_X`，由 `write()` 写出；
//! - 收到的流已剥去该字节（`activeBitStream = data + 1`），`read()` **不读**包 ID；
//! - 源 `read()` 返回 void、忽略每个 `Read` 的布尔结果；字段读取失败时保留构造默认值。
//!   本实现的 `read()` 因此也是构造 `Self::default()` 后仅在读取成功时赋值。

use crate::bitstream::BitStream;
use mc_world::item_instance::ItemInstance;

/// 源 `ID_USER_PACKET_ENUM`（`raknet/MessageIdentifiers.h`）= 129。
pub const ID_USER_PACKET_ENUM: u8 = 129;

/// 源 `MinecraftPacketIds`（`network/Packet.h:8-80`）全部枚举值。
pub mod packet_id {
    pub const KEEPALIVE: u8 = 0;
    pub const LOGIN: u8 = 1;
    pub const LOGINSTATUS: u8 = 2;
    pub const READY: u8 = 3;
    pub const MESSAGE: u8 = 4;
    pub const SETTIME: u8 = 5;
    pub const STARTGAME: u8 = 6;
    pub const ADDMOB: u8 = 7;
    pub const ADDPLAYER: u8 = 8;
    pub const REMOVEPLAYER: u8 = 9;
    pub const TELEPORTENTITY: u8 = 10;
    pub const ADDENTITY: u8 = 11;
    pub const REMOVEENTITY: u8 = 12;
    pub const ADDITEMENTITY: u8 = 13;
    pub const TAKEITEMENTITY: u8 = 14;
    pub const MOVEENTITY: u8 = 15;
    pub const MOVEENTITY_POS: u8 = 16;
    pub const MOVEENTITY_ROT: u8 = 17;
    pub const MOVEENTITY_POSROT: u8 = 18;
    pub const MOVEPLAYER: u8 = 19;
    pub const PLACEBLOCK: u8 = 20;
    pub const REMOVEBLOCK: u8 = 21;
    pub const UPDATEBLOCK: u8 = 22;
    pub const ADDPAINTING: u8 = 23;
    pub const EXPLODE: u8 = 24;
    pub const LEVELEVENT: u8 = 25;
    pub const TILEEVENT: u8 = 26;
    pub const ENTITYEVENT: u8 = 27;
    pub const REQUESTCHUNK: u8 = 28;
    pub const CHUNKDATA: u8 = 29;
    pub const PLAYEREQUIPMENT: u8 = 30;
    pub const PLAYERARMOREQUIPMENT: u8 = 31;
    pub const INTERACT: u8 = 32;
    pub const USEITEM: u8 = 33;
    pub const PLAYERACTION: u8 = 34;
    pub const UPDATEARMOR: u8 = 35;
    pub const HURTARMOR: u8 = 36;
    pub const SETENTITYDATA: u8 = 37;
    pub const SETENTITYMOTION: u8 = 38;
    pub const SETHEALTH: u8 = 39;
    pub const SETSPAWNPOSITION: u8 = 40;
    pub const ANIMATE: u8 = 41;
    pub const RESPAWN: u8 = 42;
    pub const SENDINVENTORY: u8 = 43;
    pub const DROPITEM: u8 = 44;
    pub const CONTAINEROPEN: u8 = 45;
    pub const CONTAINERCLOSE: u8 = 46;
    pub const CONTAINERSETSLOT: u8 = 47;
    pub const CONTAINERSETDATA: u8 = 48;
    pub const CONTAINERSETCONTENT: u8 = 49;
    pub const CONTAINERACK: u8 = 50;
    pub const CHAT: u8 = 51;
    pub const SIGNUPDATE: u8 = 52;
    pub const ADVENTURESETTINGS: u8 = 53;
    /// 源 `PACKET_END_ID`（= 54）。
    pub const END_ID: u8 = 54;
}

/// 源 `PacketUtil`（`network/Packet.cpp:176-213`）。
pub mod packet_util {
    use super::*;

    /// 源 `Rot_degreesToChar`（Packet.cpp:178-180）：`(signed char)(rot/360 * 256)`。
    pub fn rot_degrees_to_char(rot: f32) -> i8 {
        ((rot / 360.0f32 * 256.0f32) as i32) as i8
    }

    /// 源 `Rot_charToDegrees`（Packet.cpp:181-183）：`rot/256.0f * 360.0f`。
    pub fn rot_char_to_degrees(rot: i8) -> f32 {
        rot as f32 / 256.0f32 * 360.0f32
    }

    /// 源 `writeItemInstance`（Packet.cpp:195-202）：`short id; uchar count; short aux`。
    pub fn write_item_instance(item: &ItemInstance, bs: &mut BitStream) {
        bs.write_i16(item.id as i16);
        bs.write_u8(item.count as u8);
        bs.write_i16(item.aux_value as i16);
    }

    /// 源 `readItemInstance`（Packet.cpp:204-211）。
    pub fn read_item_instance(bs: &mut BitStream) -> Option<ItemInstance> {
        let id = bs.read_i16()?;
        let count = bs.read_u8()?;
        let aux = bs.read_i16()?;
        Some(ItemInstance::new(id as i32, count as i32, aux as i32))
    }
}

/// 源 `LoginPacket`（LoginPacket.h:6-50）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginPacket {
    pub client_name: String,
    pub client_network_version: i32,
    pub client_network_lowest_supported_version: i32,
}

impl Default for LoginPacket {
    fn default() -> Self {
        LoginPacket {
            client_name: String::new(),
            client_network_version: -1,
            client_network_lowest_supported_version: -1,
        }
    }
}

impl LoginPacket {
    /// 源 `write`（LoginPacket.h:26-32）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::LOGIN);
        bs.write_rak_string(&self.client_name);
        bs.write_i32(self.client_network_version);
        bs.write_i32(self.client_network_lowest_supported_version);
    }

    /// 源 `read`（LoginPacket.h:34-44）：名字之后 `unread > 0` 才读版本字段。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(name) = bs.read_rak_string() {
            p.client_name = name;
        }
        if bs.number_of_unread_bits() > 0 {
            if let Some(v) = bs.read_i32() {
                p.client_network_version = v;
            }
            if let Some(v) = bs.read_i32() {
                p.client_network_lowest_supported_version = v;
            }
        }
        p
    }
}

/// 源 `LoginStatusPacket`（LoginStatusPacket.h:8-44）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoginStatusPacket {
    pub status: i32,
}

impl LoginStatusPacket {
    /// 源 `write`（LoginStatusPacket.h:21-25）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::LOGINSTATUS);
        bs.write_i32(self.status);
    }

    /// 源 `read`（LoginStatusPacket.h:27-30）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.status = v;
        }
        p
    }
}

/// 源 `LoginStatus` 命名空间（LoginStatusPacket.h:11-15）。
pub mod login_status {
    pub const SUCCESS: i32 = 0;
    pub const FAILED_CLIENT_OLD: i32 = 1;
    pub const FAILED_SERVER_OLD: i32 = 2;
}

/// 源 `ReadyPacket`（ReadyPacket.h:6-36）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadyPacket {
    /// 源 `char type`（MSVC 上 char 是 1 字节有符号）。
    pub type_: i8,
}

/// 源 `ReadyPacket::READY_*` 常量。
pub mod ready {
    pub const UNDEFINED: i8 = 0;
    pub const CLIENTGENERATION: i8 = 1;
    pub const REQUESTEDCHUNKS: i8 = 2;
}

impl ReadyPacket {
    /// 源 `write`（ReadyPacket.h:23-27）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::READY);
        bs.write_i8(self.type_);
    }

    /// 源 `read`（ReadyPacket.h:29-32）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i8() {
            p.type_ = v;
        }
        p
    }
}

/// 源 `MessagePacket`（MessagePacket.h:6-40）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessagePacket {
    pub message: String,
}

impl MessagePacket {
    /// 源 `write`（MessagePacket.h:21-26）：`Write(RakString)`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::MESSAGE);
        bs.write_rak_string(&self.message);
    }

    /// 源 `read`（MessagePacket.h:28-31）：`Read(RakString)`。
    pub fn read(bs: &mut BitStream) -> Self {
        MessagePacket {
            message: bs.read_rak_string().unwrap_or_default(),
        }
    }
}

/// 源 `SetTimePacket`（SetTimePacket.h:6-34）。源字段是 `long`（Windows/Android 上 4 字节）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetTimePacket {
    pub time: i32,
}

impl SetTimePacket {
    /// 源 `write`（SetTimePacket.h:17-21）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::SETTIME);
        bs.write_i32(self.time);
    }

    /// 源 `read`（SetTimePacket.h:23-26）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.time = v;
        }
        p
    }
}

/// 源 `AnimatePacket`（AnimatePacket.h:6-42）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnimatePacket {
    pub entity_id: i32,
    pub action: i8,
}

impl AnimatePacket {
    /// 源 `AnimatePacket::Swing` / `WAKE_UP`（AnimatePacket.h:10-11）。
    pub const SWING: i8 = 1;
    pub const WAKE_UP: i8 = 3;

    /// 源 `write`（AnimatePacket.h:26-32）：action（char）在前、entityId（int）在后。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::ANIMATE);
        bs.write_i8(self.action);
        bs.write_i32(self.entity_id);
    }

    /// 源 `read`（AnimatePacket.h:34-38）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i8() {
            p.action = v;
        }
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        p
    }
}

/// 源 `ChatPacket`（ChatPacket.h:5-44）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatPacket {
    pub message: String,
    /// 源默认构造不初始化 `isSystem`；Rust 默认 `false`（差异登记）。
    pub is_system: bool,
}

impl ChatPacket {
    pub const MAX_CHAT_LENGTH: usize = 100;
    /// 源 `MAX_LENGTH = MAX_CHAT_LENGTH + Player::MAX_NAME_LENGTH`（Player.h:122 → 16）。
    pub const MAX_LENGTH: usize = Self::MAX_CHAT_LENGTH + 16;

    /// 源构造（ChatPacket.h:16-23）：超过 `MAX_LENGTH` 截断。
    pub fn new(message: &str, is_system: bool) -> Self {
        let bytes = message.as_bytes();
        let message = if bytes.len() > Self::MAX_LENGTH {
            String::from_utf8_lossy(&bytes[..Self::MAX_LENGTH]).into_owned()
        } else {
            message.to_string()
        };
        ChatPacket { message, is_system }
    }

    /// 源 `write`（ChatPacket.h:22-25）：`Write(message.c_str())` → RakString::Serialize。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::CHAT);
        bs.write_rak_string(&self.message);
    }

    /// 源 `read`（ChatPacket.h:27-31）：`Read(char*)` → `RakString::Deserialize(char*, bs)`
    /// （**长度 0 时不做字节对齐**，与 `Read(RakString)` 不同）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(s) = read_c_string(bs) {
            p.message = s;
        }
        p
    }
}

/// 源 `RakString::Deserialize(char*, BitStream*)`（RakString.cpp:1016-1028）：
/// 读 u16 长度；`l > 0` 时 `ReadAlignedBytes(l)`；失败返回空串；`l == 0` 时**不对齐**。
fn read_c_string(bs: &mut BitStream) -> Option<String> {
    let l = bs.read_u16()?;
    if l > 0 {
        let bytes = bs.read_aligned_bytes(l as usize)?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    } else {
        Some(String::new())
    }
}

/// 源 `DropItemPacket`（DropItemPacket.h:6-42）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropItemPacket {
    pub entity_id: i32,
    pub drop_type: u8,
    pub item: ItemInstance,
}

impl Default for DropItemPacket {
    fn default() -> Self {
        DropItemPacket {
            entity_id: 0,
            drop_type: 0,
            item: ItemInstance::null(),
        }
    }
}

impl DropItemPacket {
    /// 源 `write`（DropItemPacket.h:20-26）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::DROPITEM);
        bs.write_i32(self.entity_id);
        bs.write_u8(self.drop_type);
        packet_util::write_item_instance(&self.item, bs);
    }

    /// 源 `read`（DropItemPacket.h:28-33）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_u8() {
            p.drop_type = v;
        }
        if let Some(item) = packet_util::read_item_instance(bs) {
            p.item = item;
        }
        p
    }
}

/// 源 `PlayerActionPacket`（PlayerActionPacket.h:6-60）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerActionPacket {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub face: i32,
    pub action: i32,
    pub entity_id: i32,
}

/// 源 `PlayerActionPacket::*` 常量（PlayerActionPacket.h:10-16）。
pub mod player_action {
    pub const START_DESTROY_BLOCK: i32 = 0;
    pub const ABORT_DESTROY_BLOCK: i32 = 1;
    pub const STOP_DESTROY_BLOCK: i32 = 2;
    pub const GET_UPDATED_BLOCK: i32 = 3;
    pub const DROP_ITEM: i32 = 4;
    pub const RELEASE_USE_ITEM: i32 = 5;
    pub const STOP_SLEEPING: i32 = 6;
}

impl PlayerActionPacket {
    /// 源 `write`（PlayerActionPacket.h:35-42）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::PLAYERACTION);
        bs.write_i32(self.action);
        bs.write_i32(self.x);
        bs.write_i32(self.y);
        bs.write_i32(self.z);
        bs.write_i32(self.face);
        bs.write_i32(self.entity_id);
    }

    /// 源 `read`（PlayerActionPacket.h:44-51）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.action = v;
        }
        if let Some(v) = bs.read_i32() {
            p.x = v;
        }
        if let Some(v) = bs.read_i32() {
            p.y = v;
        }
        if let Some(v) = bs.read_i32() {
            p.z = v;
        }
        if let Some(v) = bs.read_i32() {
            p.face = v;
        }
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        p
    }
}

/// 源 `RemoveBlockPacket`（RemoveBlockPacket.h:8-48）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoveBlockPacket {
    pub entity_id: i32,
    pub x: i32,
    pub z: i32,
    pub y: u8,
}

impl RemoveBlockPacket {
    /// 源 `write`（RemoveBlockPacket.h:28-36）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::REMOVEBLOCK);
        bs.write_i32(self.entity_id);
        bs.write_i32(self.x);
        bs.write_i32(self.z);
        bs.write_u8(self.y);
    }

    /// 源 `read`（RemoveBlockPacket.h:38-45）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_i32() {
            p.x = v;
        }
        if let Some(v) = bs.read_i32() {
            p.z = v;
        }
        if let Some(v) = bs.read_u8() {
            p.y = v;
        }
        p
    }
}

/// 源 `UpdateBlockPacket`（UpdateBlockPacket.h:6-50）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateBlockPacket {
    pub x: i32,
    pub z: i32,
    pub y: u8,
    pub block_id: u8,
    pub block_data: u8,
}

impl UpdateBlockPacket {
    /// 源 `write`（UpdateBlockPacket.h:28-36）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::UPDATEBLOCK);
        bs.write_i32(self.x);
        bs.write_i32(self.z);
        bs.write_u8(self.y);
        bs.write_u8(self.block_id);
        bs.write_u8(self.block_data);
    }

    /// 源 `read`（UpdateBlockPacket.h:39-47）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.x = v;
        }
        if let Some(v) = bs.read_i32() {
            p.z = v;
        }
        if let Some(v) = bs.read_u8() {
            p.y = v;
        }
        if let Some(v) = bs.read_u8() {
            p.block_id = v;
        }
        if let Some(v) = bs.read_u8() {
            p.block_data = v;
        }
        p
    }
}

/// 源 `RequestChunkPacket`（RequestChunkPacket.h:6-38）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestChunkPacket {
    pub x: i32,
    pub z: i32,
}

impl RequestChunkPacket {
    /// 源 `write`（RequestChunkPacket.h:22-28）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::REQUESTCHUNK);
        bs.write_i32(self.x);
        bs.write_i32(self.z);
    }

    /// 源 `read`（RequestChunkPacket.h:30-33）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.x = v;
        }
        if let Some(v) = bs.read_i32() {
            p.z = v;
        }
        p
    }
}

/// 源 `InteractPacket`（InteractPacket.h:6-40）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InteractPacket {
    pub action: i8,
    pub source_id: i32,
    pub target_id: i32,
}

impl InteractPacket {
    /// 源 `write`（InteractPacket.h:25-32）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::INTERACT);
        bs.write_i8(self.action);
        bs.write_i32(self.source_id);
        bs.write_i32(self.target_id);
    }

    /// 源 `read`（InteractPacket.h:34-39）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i8() {
            p.action = v;
        }
        if let Some(v) = bs.read_i32() {
            p.source_id = v;
        }
        if let Some(v) = bs.read_i32() {
            p.target_id = v;
        }
        p
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_ids_match_source_enum() {
        assert_eq!(ID_USER_PACKET_ENUM, 129);
        assert_eq!(packet_id::KEEPALIVE, 0);
        assert_eq!(packet_id::LOGIN, 1);
        assert_eq!(packet_id::LOGINSTATUS, 2);
        assert_eq!(packet_id::READY, 3);
        assert_eq!(packet_id::MESSAGE, 4);
        assert_eq!(packet_id::SETTIME, 5);
        assert_eq!(packet_id::REQUESTCHUNK, 28);
        assert_eq!(packet_id::PLAYERACTION, 34);
        assert_eq!(packet_id::ANIMATE, 41);
        assert_eq!(packet_id::DROPITEM, 44);
        assert_eq!(packet_id::CHAT, 51);
        assert_eq!(packet_id::ADVENTURESETTINGS, 53);
        assert_eq!(packet_id::END_ID, 54);
    }

    #[test]
    fn rotation_helpers_match_source_formula() {
        assert_eq!(packet_util::rot_degrees_to_char(0.0), 0);
        assert_eq!(packet_util::rot_degrees_to_char(90.0), 64);
        assert_eq!(packet_util::rot_degrees_to_char(180.0), -128);
        assert_eq!(packet_util::rot_degrees_to_char(-90.0), -64);
        assert_eq!(packet_util::rot_char_to_degrees(64), 90.0);
        assert_eq!(packet_util::rot_char_to_degrees(-64), -90.0);
        // 源是 (signed char)(rot/360*256)：360° 回绕到 0
        assert_eq!(packet_util::rot_degrees_to_char(360.0), 0);
    }

    #[test]
    fn item_instance_wire_roundtrip() {
        let item = ItemInstance::new(256, 1, 3);
        let mut bs = BitStream::new();
        packet_util::write_item_instance(&item, &mut bs);
        assert_eq!(bs.number_of_bits_used(), 16 + 8 + 16);
        let mut rd = BitStream::from_data(bs.data());
        assert_eq!(packet_util::read_item_instance(&mut rd), Some(item));
    }

    #[test]
    fn item_instance_wire_truncates_like_source() {
        // 源: short id = item.id; unsigned char count = item.count; short aux = aux
        let item = ItemInstance::new(0x1234_5678, 300, -2);
        let mut bs = BitStream::new();
        packet_util::write_item_instance(&item, &mut bs);
        let mut rd = BitStream::from_data(bs.data());
        let out = packet_util::read_item_instance(&mut rd).expect("read");
        assert_eq!(out.id, (0x1234_5678u32 as i16) as i32);
        assert_eq!(out.count, 44);
        assert_eq!(out.aux_value, -2);
    }

    #[test]
    fn chat_packet_constructor_truncates_to_max_length() {
        let long = "x".repeat(ChatPacket::MAX_LENGTH + 5);
        let p = ChatPacket::new(&long, true);
        assert_eq!(p.message.len(), ChatPacket::MAX_LENGTH);
        assert!(p.is_system);
    }
}
