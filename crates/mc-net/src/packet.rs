//! 网络包 codec 第一批（源 `network/Packet.h` / `network/Packet.cpp` /
//! `network/packet/*.h`；PORT-NET-002）。
//!
//! 约定（源 `RakNetInstance.cpp:177-233`）：
//! - 线上首个字节是 `ID_USER_PACKET_ENUM + PACKET_X`，由 `write()` 写出；
//! - 收到的流已剥去该字节（`activeBitStream = data + 1`），`read()` **不读**包 ID；
//! - 源 `read()` 返回 void、忽略每个 `Read` 的布尔结果；字段读取失败时保留构造默认值。
//!   本实现的 `read()` 因此也是构造 `Self::default()` 后仅在读取成功时赋值。

use crate::bitstream::BitStream;
use mc_world::entity::item::ItemEntity;
use mc_world::entity::mob::player::Player;
use mc_world::entity::mob::Mob;
use mc_world::entity::synched::{DataItem, SynchedEntityData};
use mc_world::level::AdventureSettings;

pub mod registry;
use mc_world::item_instance::ItemInstance;
pub use registry::{create_and_read, create_packet, Packet};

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
/// 源 `InteractPacket::Interact/Attack`（InteractPacket.h:9-10）。
pub mod interact {
    pub const INTERACT: i8 = 1;
    pub const ATTACK: i8 = 2;
}

/// 源 `TilePos`（Explode 包的目标方块相对坐标）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TilePos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// 源 `SetEntityMotionPacket`（SetEntityMotionPacket.h:10-70）。
///
/// write 把速度钳到 `±3.9` 再 `* 8000` 截断为 `short`；read 再 `/ 8000.0f` 还原。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SetEntityMotionPacket {
    pub id: i32,
    pub xd: f32,
    pub yd: f32,
    pub zd: f32,
}

impl SetEntityMotionPacket {
    pub const MAX_MOTION: f32 = 3.9;

    /// 源 `write`（SetEntityMotionPacket.h:30-45）。
    pub fn write(&self, bs: &mut BitStream) {
        const M: f32 = SetEntityMotionPacket::MAX_MOTION;
        let xa = (8000.0f32 * self.xd.clamp(-M, M)) as i16;
        let ya = (8000.0f32 * self.yd.clamp(-M, M)) as i16;
        let za = (8000.0f32 * self.zd.clamp(-M, M)) as i16;
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::SETENTITYMOTION);
        bs.write_i32(self.id);
        bs.write_i16(xa);
        bs.write_i16(ya);
        bs.write_i16(za);
    }

    /// 源 `read`（SetEntityMotionPacket.h:47-59）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.id = v;
        }
        if let Some(v) = bs.read_i16() {
            p.xd = v as f32 / 8000.0f32;
        }
        if let Some(v) = bs.read_i16() {
            p.yd = v as f32 / 8000.0f32;
        }
        if let Some(v) = bs.read_i16() {
            p.zd = v as f32 / 8000.0f32;
        }
        p
    }
}

/// 源 `RemoveEntityPacket`（RemoveEntityPacket.h:6-30）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoveEntityPacket {
    pub entity_id: i32,
}

impl RemoveEntityPacket {
    /// 源 `write`（RemoveEntityPacket.h）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::REMOVEENTITY);
        bs.write_i32(self.entity_id);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        p
    }
}

/// 源 `TakeItemEntityPacket`（TakeItemEntityPacket.h:6-32）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TakeItemEntityPacket {
    pub item_id: i32,
    pub player_id: i32,
}

impl TakeItemEntityPacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::TAKEITEMENTITY);
        bs.write_i32(self.item_id);
        bs.write_i32(self.player_id);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.item_id = v;
        }
        if let Some(v) = bs.read_i32() {
            p.player_id = v;
        }
        p
    }
}

/// 源 `HurtArmorPacket`（HurtArmorPacket.h:6-28）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HurtArmorPacket {
    pub dmg: i8,
}

impl HurtArmorPacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::HURTARMOR);
        bs.write_i8(self.dmg);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i8() {
            p.dmg = v;
        }
        p
    }
}

/// 源 `SetHealthPacket`（SetHealthPacket.h:7-40）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetHealthPacket {
    pub health: i32,
}

impl SetHealthPacket {
    /// 源 `HEALTH_MODIFY_OFFSET`（SetHealthPacket.h:10）。
    pub const HEALTH_MODIFY_OFFSET: i32 = -64;

    /// 源 `write`（:23-27）：`(signed char)health` 截断为 1 字节。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::SETHEALTH);
        bs.write_i8(self.health as i8);
    }

    /// 源 `read`（:29-34）：`health = tmpHealth`（经 signed char 扩宽）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i8() {
            p.health = v as i32;
        }
        p
    }
}

/// 源 `SetSpawnPositionPacket`（SetSpawnPositionPacket.h:6-44）。
///
/// 源 `write/read` 只编解码 `x,z,y`；`entityId` 不参与序列化。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetSpawnPositionPacket {
    pub entity_id: i32,
    pub x: i32,
    pub z: i32,
    pub y: u8,
}

impl SetSpawnPositionPacket {
    /// 源 `write`（:27-34）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::SETSPAWNPOSITION);
        bs.write_i32(self.x);
        bs.write_i32(self.z);
        bs.write_u8(self.y);
    }

    /// 源 `read`（:36-41）。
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
        p
    }
}

/// 源 `RespawnPacket`（RespawnPacket.h）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RespawnPacket {
    pub entity_id: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl RespawnPacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::RESPAWN);
        bs.write_i32(self.entity_id);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        p
    }
}

/// 源 `LevelEventPacket`（LevelEventPacket.h:6-54）：eventId/x/y/z 是 `short`，data 是 `int`。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LevelEventPacket {
    pub event_id: i16,
    pub x: i16,
    pub y: i16,
    pub z: i16,
    pub data: i32,
}

impl LevelEventPacket {
    /// 源 `write`（:26-33）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::LEVELEVENT);
        bs.write_i16(self.event_id);
        bs.write_i16(self.x);
        bs.write_i16(self.y);
        bs.write_i16(self.z);
        bs.write_i32(self.data);
    }

    /// 源 `read`（:35-43）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i16() {
            p.event_id = v;
        }
        if let Some(v) = bs.read_i16() {
            p.x = v;
        }
        if let Some(v) = bs.read_i16() {
            p.y = v;
        }
        if let Some(v) = bs.read_i16() {
            p.z = v;
        }
        if let Some(v) = bs.read_i32() {
            p.data = v;
        }
        p
    }
}

/// 源 `TileEventPacket`（TileEventPacket.h:6-40）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TileEventPacket {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub b0: i32,
    pub b1: i32,
}

impl TileEventPacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::TILEEVENT);
        bs.write_i32(self.x);
        bs.write_i32(self.y);
        bs.write_i32(self.z);
        bs.write_i32(self.b0);
        bs.write_i32(self.b1);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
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
            p.b0 = v;
        }
        if let Some(v) = bs.read_i32() {
            p.b1 = v;
        }
        p
    }
}

/// 源 `EntityEventPacket`（EntityEventPacket.h:6-34）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntityEventPacket {
    pub entity_id: i32,
    pub event_id: u8,
}

impl EntityEventPacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::ENTITYEVENT);
        bs.write_i32(self.entity_id);
        bs.write_u8(self.event_id);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_u8() {
            p.event_id = v;
        }
        p
    }
}

/// 源 `ExplodePacket`（ExplodePacket.h:8-78）：圆心/半径 + 相对圆心整格的 `i8` 偏移列表。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExplodePacket {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub r: f32,
    pub to_blow: Vec<TilePos>,
}

impl ExplodePacket {
    /// 源 `write`（ExplodePacket.h:24-48）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::EXPLODE);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
        bs.write_f32(self.r);
        let xp = self.x as i32;
        let yp = self.y as i32;
        let zp = self.z as i32;
        let count = self.to_blow.len() as i32;
        bs.write_i32(count);
        for tp in &self.to_blow {
            bs.write_i8((tp.x - xp) as i8);
            bs.write_i8((tp.y - yp) as i8);
            bs.write_i8((tp.z - zp) as i8);
        }
    }

    /// 源 `read`（ExplodePacket.h:50-76）：`count` 为负时源会 `reserve` 巨量内存（UB）；
    /// 本实现按空表处理（差异登记）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        if let Some(v) = bs.read_f32() {
            p.r = v;
        }
        let xp = p.x as i32;
        let yp = p.y as i32;
        let zp = p.z as i32;
        if let Some(count) = bs.read_i32() {
            if count > 0 {
                for _ in 0..count {
                    let (Some(xx), Some(yy), Some(zz)) = (bs.read_i8(), bs.read_i8(), bs.read_i8())
                    else {
                        break;
                    };
                    p.to_blow.push(TilePos {
                        x: xp + xx as i32,
                        y: yp + yy as i32,
                        z: zp + zz as i32,
                    });
                }
            }
        }
        p
    }
}

/// 源 `AdventureSettingsPacket`（AdventureSettingsPacket.h:8-70）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdventureSettingsPacket {
    pub flags: u32,
}

/// 源 `AdventureSettingsPacket::Flags`（AdventureSettingsPacket.h:11-18）。
pub mod adventure_flags {
    pub const WORLD_IMMUTABLE: u32 = 1;
    pub const NO_PVP: u32 = 2;
    pub const NO_PVM: u32 = 4;
    pub const NO_MVP: u32 = 8;
    pub const STATIC_TIME: u32 = 16;
    pub const SHOW_NAME_TAGS: u32 = 32;
}

impl AdventureSettingsPacket {
    /// 源 `write`（:38-42）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::ADVENTURESETTINGS);
        bs.write_u32(self.flags);
    }

    /// 源 `read`（:44-47）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_u32() {
            p.flags = v;
        }
        p
    }

    /// 源 `isSet`（:72）。
    pub fn is_set(&self, flag: u32) -> bool {
        (self.flags & flag) != 0
    }

    /// 源 `fillIn(AdventureSettings&)`（AdventureSettingsPacket.h:48-56）：
    /// `doTickTime = !isSet(StaticTime)`，其余按对应标志位赋值。
    pub fn fill_in(&self, adventure_settings: &mut AdventureSettings) {
        adventure_settings.immutable_world = self.is_set(adventure_flags::WORLD_IMMUTABLE);
        adventure_settings.no_pvp = self.is_set(adventure_flags::NO_PVP);
        adventure_settings.no_pvm = self.is_set(adventure_flags::NO_PVM);
        adventure_settings.no_mvp = self.is_set(adventure_flags::NO_MVP);
        adventure_settings.do_tick_time = !self.is_set(adventure_flags::STATIC_TIME);
        adventure_settings.show_name_tags = self.is_set(adventure_flags::SHOW_NAME_TAGS);
    }
}

/// 源 `SignUpdatePacket`（SignUpdatePacket.h:10-58）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignUpdatePacket {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub lines: [String; 4],
}

impl SignUpdatePacket {
    /// 源 `SignTileEntity::MAX_LINE_LENGTH`（SignTileEntity.h:16）。
    pub const MAX_LINE_LENGTH: usize = 15;

    /// 源 `write`（SignUpdatePacket.h:41-54）：坐标用 short/uchar 截断，四行用
    /// `RakDataOutput::writeString`（`DataIO.cpp:7-13`：**小端** u16 长度 + 原始字节）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::SIGNUPDATE);
        bs.write_i16(self.x as i16);
        bs.write_u8(self.y as u8);
        bs.write_i16(self.z as i16);
        for line in &self.lines {
            write_data_string(bs, line);
        }
    }

    /// 源 `read`（SignUpdatePacket.h:28-40）。每行读后截到 `MAX_LINE_LENGTH` 字节。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i16() {
            p.x = v as i32;
        }
        if let Some(v) = bs.read_u8() {
            p.y = v as i32;
        }
        if let Some(v) = bs.read_i16() {
            p.z = v as i32;
        }
        for i in 0..4 {
            let Some(s) = read_data_string(bs) else {
                break;
            };
            let bytes = s.as_bytes();
            let line = if bytes.len() > Self::MAX_LINE_LENGTH {
                String::from_utf8_lossy(&bytes[..Self::MAX_LINE_LENGTH]).into_owned()
            } else {
                s
            };
            p.lines[i] = line;
        }
        p
    }
}

/// 源 `BytesDataOutput::writeString`（DataIO.cpp:7-13）+ `RakDataOutput::writeBytes`
/// （RakDataIO.h:17-19）：`int length = len & 0x7fff; writeShort(length); writeBytes(bytes, length)`。
/// `writeShort` 写的是**本机字节序**（x86/ARM 小端）的 2 字节（DataIO.h:67-69）。
fn write_data_string(bs: &mut BitStream, s: &str) {
    let bytes = s.as_bytes();
    let len = (bytes.len() & 0x7fff) as u16;
    let le = len.to_le_bytes();
    bs.write_bytes_bits(&le, 16);
    bs.write_bytes_bits(&bytes[..len as usize], (len as usize) * 8);
}

/// 源 `BytesDataInput::readString`（DataIO.cpp:18-29）：`int len = readShort()`（小端）；
/// `len > MAX_STRING_LENGTH - 1`（32766）时钳制；读 `len` 字节；按 C 字符串截到首个 NUL。
/// 源对负长度未检查（`new char[len+1]` UB）；本实现按空串处理（差异登记）。
fn read_data_string(bs: &mut BitStream) -> Option<String> {
    let mut len_bytes = [0u8; 2];
    if !bs.read_bits(&mut len_bytes, 16, true) {
        return None;
    }
    let mut len = i16::from_le_bytes(len_bytes) as i32;
    if len > 32766 {
        len = 32766;
    }
    if len < 0 {
        return Some(String::new());
    }
    let mut buf = vec![0u8; len as usize];
    if len > 0 && !bs.read_bits(&mut buf, len as usize * 8, true) {
        return None;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Some(String::from_utf8_lossy(&buf[..end]).into_owned())
}

/// 源 `MoveEntityPacket`（MoveEntityPacket.h:6-28）：基类 `write` 只写包 id（PACKET_MOVEENTITY），
/// `read` 为空（源注释：`PACKET_MOVEENTITY is unknown and undefined (and not used)`）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MoveEntityPacket {
    pub entity_id: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    pub has_rot: bool,
}

impl MoveEntityPacket {
    /// 源 `write`（MoveEntityPacket.h:13-16）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::MOVEENTITY);
    }

    /// 源 `read`（MoveEntityPacket.h:18）：空。
    pub fn read(_bs: &mut BitStream) -> Self {
        Self::default()
    }
}

/// 源 `MoveEntityPacket_PosRot`（MoveEntityPacket.h:30-68）：包 id 用 `PACKET_MOVEENTITY_POSROT`。
/// 字段写出顺序：entityId, x, y, z, **yRot, xRot**。
#[derive(Debug, Clone, PartialEq)]
pub struct MoveEntityPacketPosRot {
    pub entity_id: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    pub has_rot: bool,
}

impl Default for MoveEntityPacketPosRot {
    fn default() -> Self {
        MoveEntityPacketPosRot {
            entity_id: 0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_rot: 0.0,
            y_rot: 0.0,
            has_rot: true,
        }
    }
}

impl MoveEntityPacketPosRot {
    /// 源 `write`（MoveEntityPacket.h:53-63）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::MOVEENTITY_POSROT);
        bs.write_i32(self.entity_id);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
        bs.write_f32(self.y_rot);
        bs.write_f32(self.x_rot);
    }

    /// 源 `read`（MoveEntityPacket.h:65-73）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y_rot = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x_rot = v;
        }
        p
    }
}

/// 源 `MovePlayerPacket`（MovePlayerPacket.h:6-50）：字段写出顺序 entityId,x,y,z,**yRot,xRot**。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MovePlayerPacket {
    pub entity_id: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
}

impl MovePlayerPacket {
    /// 源 `write`（MovePlayerPacket.h:26-37）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::MOVEPLAYER);
        bs.write_i32(self.entity_id);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
        bs.write_f32(self.y_rot);
        bs.write_f32(self.x_rot);
    }

    /// 源 `read`（MovePlayerPacket.h:39-50）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y_rot = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x_rot = v;
        }
        p
    }
}

/// 源 `AddEntityPacket`（AddEntityPacket.h:8-97）。
///
/// 写：`entityId; (uchar)type; x,y,z; _data; [若 _data>0：3 个 short 速度]`。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AddEntityPacket {
    pub entity_id: i32,
    /// 源 `int type`（线上是 `unsigned char` 截断）。
    pub type_: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub xd: f32,
    pub yd: f32,
    pub zd: f32,
    /// 源私有字段 `_data`（访问器 `data()`）；`> 0` 时携带速度。
    pub data: i32,
}

impl AddEntityPacket {
    /// 源 `hasMovementData()`（AddEntityPacket.h:92-94）。
    pub fn has_movement_data(&self) -> bool {
        self.data > 0
    }

    /// 源 `write`（AddEntityPacket.h:29-54）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::ADDENTITY);
        bs.write_i32(self.entity_id);
        bs.write_u8(self.type_ as u8);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
        bs.write_i32(self.data);
        if self.has_movement_data() {
            const M: f32 = 3.9;
            let xa = (8000.0f32 * self.xd.clamp(-M, M)) as i16;
            let ya = (8000.0f32 * self.yd.clamp(-M, M)) as i16;
            let za = (8000.0f32 * self.zd.clamp(-M, M)) as i16;
            bs.write_i16(xa);
            bs.write_i16(ya);
            bs.write_i16(za);
        }
    }

    /// 源 `read`（AddEntityPacket.h:56-79）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_u8() {
            p.type_ = v as i32;
        }
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        if let Some(v) = bs.read_i32() {
            p.data = v;
        }
        if p.has_movement_data() {
            if let Some(v) = bs.read_i16() {
                p.xd = v as f32 / 8000.0f32;
            }
            if let Some(v) = bs.read_i16() {
                p.yd = v as f32 / 8000.0f32;
            }
            if let Some(v) = bs.read_i16() {
                p.zd = v as f32 / 8000.0f32;
            }
        }
        p
    }
}

/// 源 `AddItemEntityPacket`（AddItemEntityPacket.h:10-72）。
#[derive(Debug, Clone, PartialEq)]
pub struct AddItemEntityPacket {
    pub id: i32,
    pub item_id: i16,
    pub item_count: u8,
    pub aux_value: i16,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// 源私有 `signed char _xa/_ya/_za`：速度 × 128 的量化值；由访问器 `xa()` 还原。
    pub xa: i8,
    pub ya: i8,
    pub za: i8,
}

impl Default for AddItemEntityPacket {
    fn default() -> Self {
        AddItemEntityPacket {
            id: 0,
            item_id: 0,
            item_count: 0,
            aux_value: 0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            xa: 0,
            ya: 0,
            za: 0,
        }
    }
}

impl AddItemEntityPacket {
    /// 源 `AddItemEntityPacket(const ItemEntity*)`（AddItemEntityPacket.h:16-28）：
    /// item 字段做 short/uchar/short 截断；速度量化为 `(xd * 128.0) as signed char`（:24-26）。
    pub fn from_item_entity(item_entity: &ItemEntity) -> Self {
        let e = &item_entity.entity;
        AddItemEntityPacket {
            id: e.entity_id,
            item_id: item_entity.item.id as i16,
            item_count: item_entity.item.count as u8,
            aux_value: item_entity.item.aux() as i16,
            x: e.x,
            y: e.y,
            z: e.z,
            xa: (e.xd * 128.0) as i8,
            ya: (e.yd * 128.0) as i8,
            za: (e.zd * 128.0) as i8,
        }
    }

    /// 源 `xa()`（AddItemEntityPacket.h:66）。
    pub fn xa(&self) -> f32 {
        self.xa as f32 / 128.0f32
    }

    /// 源 `ya()`。
    pub fn ya(&self) -> f32 {
        self.ya as f32 / 128.0f32
    }

    /// 源 `za()`。
    pub fn za(&self) -> f32 {
        self.za as f32 / 128.0f32
    }

    /// 源 `write`（AddItemEntityPacket.h:44-62）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::ADDITEMENTITY);
        bs.write_i32(self.id);
        bs.write_i16(self.item_id);
        bs.write_u8(self.item_count);
        bs.write_i16(self.aux_value);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
        bs.write_i8(self.xa);
        bs.write_i8(self.ya);
        bs.write_i8(self.za);
    }

    /// 源 `read`（AddItemEntityPacket.h:30-42）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.id = v;
        }
        if let Some(v) = bs.read_i16() {
            p.item_id = v;
        }
        if let Some(v) = bs.read_u8() {
            p.item_count = v;
        }
        if let Some(v) = bs.read_i16() {
            p.aux_value = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        if let Some(v) = bs.read_i8() {
            p.xa = v;
        }
        if let Some(v) = bs.read_i8() {
            p.ya = v;
        }
        if let Some(v) = bs.read_i8() {
            p.za = v;
        }
        p
    }
}

/// 源 `AddPaintingPacket`（AddPaintingPacket.h:5-37）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddPaintingPacket {
    pub entity_id: i32,
    pub x_tile: i32,
    pub y_tile: i32,
    pub z_tile: i32,
    pub dir: i32,
    pub motive: String,
}

impl Default for AddPaintingPacket {
    fn default() -> Self {
        // 源默认构造：dir = -1，其余 0
        AddPaintingPacket {
            entity_id: 0,
            x_tile: 0,
            y_tile: 0,
            z_tile: 0,
            dir: -1,
            motive: String::new(),
        }
    }
}

impl AddPaintingPacket {
    /// 源 `write`（AddPaintingPacket.h:20-29）：motive 走 `Write(RakString)`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::ADDPAINTING);
        bs.write_i32(self.entity_id);
        bs.write_i32(self.x_tile);
        bs.write_i32(self.y_tile);
        bs.write_i32(self.z_tile);
        bs.write_i32(self.dir);
        bs.write_rak_string(&self.motive);
    }

    /// 源 `read`（AddPaintingPacket.h:30-38）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_i32() {
            p.x_tile = v;
        }
        if let Some(v) = bs.read_i32() {
            p.y_tile = v;
        }
        if let Some(v) = bs.read_i32() {
            p.z_tile = v;
        }
        if let Some(v) = bs.read_i32() {
            p.dir = v;
        }
        if let Some(s) = bs.read_rak_string() {
            p.motive = s;
        }
        p
    }
}

/// 源 `RemovePlayerPacket`（RemovePlayerPacket.h:6-36）。
/// `owner` 是 `RakNetGUID`：源 `BitStream::Write(const RakNetGUID&)` 只写 `g`（`uint64_t`，大端 8 字节）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemovePlayerPacket {
    pub entity_id: i32,
    pub owner: u64,
}

impl RemovePlayerPacket {
    /// 源 `write`（RemovePlayerPacket.h:19-25）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::REMOVEPLAYER);
        bs.write_i32(self.entity_id);
        bs.write_u64(self.owner);
    }

    /// 源 `read`（RemovePlayerPacket.h:27-31）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_u64() {
            p.owner = v;
        }
        p
    }
}

/// 源 `PlayerEquipmentPacket`（PlayerEquipmentPacket.h）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerEquipmentPacket {
    pub entity_id: i32,
    pub item_id: u16,
    pub item_aux_value: u16,
}

impl PlayerEquipmentPacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::PLAYEREQUIPMENT);
        bs.write_i32(self.entity_id);
        bs.write_u16(self.item_id);
        bs.write_u16(self.item_aux_value);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_u16() {
            p.item_id = v;
        }
        if let Some(v) = bs.read_u16() {
            p.item_aux_value = v;
        }
        p
    }
}

/// 源 `PlayerArmorEquipmentPacket`（PlayerArmorEquipmentPacket.h:9-77）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerArmorEquipmentPacket {
    pub entity_id: i32,
    pub head: i8,
    pub torso: i8,
    pub legs: i8,
    pub feet: i8,
}

impl PlayerArmorEquipmentPacket {
    /// 源 `PlayerArmorEquipmentPacket(Player* player)`（PlayerArmorEquipmentPacket.h:22-29 / get :61-67）：
    /// `getArmor(slot)` 为空（源 NULL）→ -1，否则 `(id - 256) as signed char`。
    pub fn from_player(p: &Player) -> Self {
        let get = |slot: usize| -> i8 {
            let item = p.get_armor(slot);
            if item.is_null() {
                -1
            } else {
                (item.id - 256) as i8
            }
        };
        PlayerArmorEquipmentPacket {
            entity_id: p.mob.entity.entity_id,
            head: get(0),
            torso: get(1),
            legs: get(2),
            feet: get(3),
        }
    }

    /// 源 `fillIn(Player*)`（PlayerArmorEquipmentPacket.h:53-58 + set :69-75）：
    /// `s < 0` → `setArmor(slot, NULL)`；否则 `ItemInstance(s + 256, 1, 0)`。
    /// 槽序：head=SLOT_HEAD(0)、torso=SLOT_TORSO(1)、legs=SLOT_LEGS(2)、feet=SLOT_FEET(3)。
    pub fn fill_in(&self, player: &mut Player) {
        let set = |player: &mut Player, s: i8, slot: usize| {
            if s < 0 {
                player.set_armor(slot, None);
            } else {
                let item = ItemInstance::new(s as i32 + 256, 1, 0);
                player.set_armor(slot, Some(&item));
            }
        };
        set(player, self.head, 0);
        set(player, self.torso, 1);
        set(player, self.legs, 2);
        set(player, self.feet, 3);
    }

    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::PLAYERARMOREQUIPMENT);
        bs.write_i32(self.entity_id);
        bs.write_i8(self.head);
        bs.write_i8(self.torso);
        bs.write_i8(self.legs);
        bs.write_i8(self.feet);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_i8() {
            p.head = v;
        }
        if let Some(v) = bs.read_i8() {
            p.torso = v;
        }
        if let Some(v) = bs.read_i8() {
            p.legs = v;
        }
        if let Some(v) = bs.read_i8() {
            p.feet = v;
        }
        p
    }
}

/// 源 `UpdateArmorPacket`（UpdateArmorPacket.h:6-25）：**空包体**，只有包 id。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateArmorPacket;

impl UpdateArmorPacket {
    /// 源 `write`（UpdateArmorPacket.h:16-21）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::UPDATEARMOR);
    }

    /// 源 `read`（UpdateArmorPacket.h:23-26）：空。
    pub fn read(_bs: &mut BitStream) -> Self {
        UpdateArmorPacket
    }
}

/// 源 `RakDataOutput`（RakDataIO.h:10-27）：`writeBytes(data, bytes)` =
/// `_bitStream.WriteBits(data, bytes * 8)`（rightAlignedBits 默认 true）。
struct BitDataOutput<'a> {
    bs: &'a mut BitStream,
}

impl mc_core::data_io::DataOutput for BitDataOutput<'_> {
    fn write_bytes(&mut self, data: &[u8]) {
        self.bs.write_bytes_bits(data, data.len() * 8);
    }
}

/// 源 `RakDataInput`（RakDataIO.h:30-47）：`readBytes(data, bytes)` =
/// `_bitStream.ReadBits(data, bytes * 8)`（忽略返回值）。读取失败时源目标内存未初始化
/// （UB）；这里清零（差异登记）。
struct BitDataInput<'a> {
    bs: &'a mut BitStream,
}

impl mc_core::data_io::DataInput for BitDataInput<'_> {
    fn read_bytes(&mut self, out: &mut [u8]) {
        if !self.bs.read_bits(out, out.len() * 8, true) {
            for b in out.iter_mut() {
                *b = 0;
            }
        }
    }
}

/// 源 `AddMobPacket`（AddMobPacket.h:11-76）。
///
/// 写侧用 `entity_data` 做 `packAll`（源 `_entityData` 由 `Mob*` 构造设置；默认构造为 NULL，
/// 源写空包会解引用 NULL —— Rust 默认空数据只写 EOF）；读侧把解包结果存进 `unpack`。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AddMobPacket {
    pub entity_id: i32,
    pub type_: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    /// 写侧数据源（源 `_entityData`）。
    pub entity_data: SynchedEntityData,
    /// 读侧解包列表（源 `unpack`）。
    pub unpack: Vec<DataItem>,
}

impl AddMobPacket {
    /// 源 `AddMobPacket(const Mob*)`（AddMobPacket.h:21-31）。
    pub fn from_mob(mob: &Mob) -> Self {
        let e = &mob.entity;
        AddMobPacket {
            entity_id: e.entity_id,
            type_: e.entity_type,
            x: e.x,
            y: e.y,
            z: e.z,
            x_rot: e.x_rot,
            y_rot: e.y_rot,
            entity_data: mob.entity_data.clone(),
            unpack: Vec::new(),
        }
    }

    /// 源 `write`（AddMobPacket.h:37-48）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::ADDMOB);
        bs.write_i32(self.entity_id);
        bs.write_i32(self.type_);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
        bs.write_i8(packet_util::rot_degrees_to_char(self.y_rot));
        bs.write_i8(packet_util::rot_degrees_to_char(self.x_rot));
        let mut out = BitDataOutput { bs };
        self.entity_data.pack_all(&mut out);
    }

    /// 源 `read`（AddMobPacket.h:50-62）。
    ///
    /// 注意源第 59 行：`yRot = PacketUtil::Rot_degreesToChar(ry)`（不是
    /// `Rot_charToDegrees`）——原样锁定该行为；xRot 才用 `Rot_charToDegrees(rx)`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_i32() {
            p.type_ = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        let ry = bs.read_i8();
        let rx = bs.read_i8();
        {
            let mut inp = BitDataInput { bs };
            p.unpack = SynchedEntityData::unpack(&mut inp);
        }
        if let Some(ry) = ry {
            p.y_rot = packet_util::rot_degrees_to_char(ry as f32) as f32;
        }
        if let Some(rx) = rx {
            p.x_rot = packet_util::rot_char_to_degrees(rx);
        }
        p
    }
}

/// 源 `AddPlayerPacket`（AddPlayerPacket.h:12-110）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AddPlayerPacket {
    /// 源 `RakNet::RakNetGUID owner`：线上只写 `g`（u64 大端）。
    pub owner: u64,
    pub name: String,
    pub entity_id: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    pub carried_item_id: i16,
    pub carried_item_aux_value: i16,
    /// 写侧数据源（源 `_entityData`）。
    pub entity_data: SynchedEntityData,
    /// 读侧解包列表（源 `unpack`）。
    pub unpack: Vec<DataItem>,
}

impl AddPlayerPacket {
    /// 源 `AddPlayerPacket(const Player* p)`（AddPlayerPacket.h:15-32）：
    /// `y = p->y - p->heightOffset`；carried 字段取 `inventory->getSelected()`（空槽 0/0）；
    /// `_entityData = p->getEntityData()`。
    pub fn from_player(p: &Player) -> Self {
        let e = &p.mob.entity;
        let mut packet = AddPlayerPacket {
            owner: p.owner,
            name: p.name.clone(),
            entity_id: e.entity_id,
            x: e.x,
            y: e.y - e.height_offset,
            z: e.z,
            x_rot: e.x_rot,
            y_rot: e.y_rot,
            carried_item_id: 0,
            carried_item_aux_value: 0,
            entity_data: p.mob.entity_data.clone(),
            unpack: Vec::new(),
        };
        if let Some(item) = p.inventory.get_selected() {
            packet.carried_item_id = item.id as i16;
            packet.carried_item_aux_value = item.aux_value as i16;
        }
        packet
    }

    /// 源 `write`（AddPlayerPacket.h:56-77）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::ADDPLAYER);
        bs.write_u64(self.owner);
        bs.write_rak_string(&self.name);
        bs.write_i32(self.entity_id);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
        bs.write_i8(packet_util::rot_degrees_to_char(self.y_rot));
        bs.write_i8(packet_util::rot_degrees_to_char(self.x_rot));
        bs.write_i16(self.carried_item_id);
        bs.write_i16(self.carried_item_aux_value);
        let mut out = BitDataOutput { bs };
        self.entity_data.pack_all(&mut out);
    }

    /// 源 `read`（AddPlayerPacket.h:79-97）。
    /// 源第 72 行：`yRot = PacketUtil::Rot_degreesToChar(ry)` 原样锁定。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_u64() {
            p.owner = v;
        }
        if let Some(name) = bs.read_rak_string() {
            p.name = name;
        }
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        let ry = bs.read_i8();
        let rx = bs.read_i8();
        if let Some(v) = bs.read_i16() {
            p.carried_item_id = v;
        }
        if let Some(v) = bs.read_i16() {
            p.carried_item_aux_value = v;
        }
        {
            let mut inp = BitDataInput { bs };
            p.unpack = SynchedEntityData::unpack(&mut inp);
        }
        if let Some(ry) = ry {
            p.y_rot = packet_util::rot_degrees_to_char(ry as f32) as f32;
        }
        if let Some(rx) = rx {
            p.x_rot = packet_util::rot_char_to_degrees(rx);
        }
        p
    }
}

/// 源 `SetEntityDataPacket`（SetEntityDataPacket.h:10-54）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SetEntityDataPacket {
    pub id: i32,
    /// 源 `packedItems`（写侧由 `SynchedEntityData::packDirty()` 提供，读侧由 `unpack` 解出）。
    pub packed_items: Vec<DataItem>,
}

impl SetEntityDataPacket {
    /// 源 `write`（SetEntityDataPacket.h:33-40）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::SETENTITYDATA);
        bs.write_i32(self.id);
        let mut out = BitDataOutput { bs };
        SynchedEntityData::pack(&self.packed_items, &mut out);
    }

    /// 源 `read`（SetEntityDataPacket.h:42-47）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.id = v;
        }
        let mut inp = BitDataInput { bs };
        p.packed_items = SynchedEntityData::unpack(&mut inp);
        p
    }

    /// 源 `getUnpackedData()`（SetEntityDataPacket.h:53-55）。
    pub fn get_unpacked_data(&self) -> &[DataItem] {
        &self.packed_items
    }
}

/// 源 `ContainerOpenPacket`（ContainerOpenPacket.h:8-47）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContainerOpenPacket {
    pub container_id: u8,
    pub type_: u8,
    pub size: u8,
    pub title: String,
}

impl ContainerOpenPacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::CONTAINEROPEN);
        bs.write_u8(self.container_id);
        bs.write_u8(self.type_);
        bs.write_u8(self.size);
        bs.write_rak_string(&self.title);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_u8() {
            p.container_id = v;
        }
        if let Some(v) = bs.read_u8() {
            p.type_ = v;
        }
        if let Some(v) = bs.read_u8() {
            p.size = v;
        }
        if let Some(v) = bs.read_rak_string() {
            p.title = v;
        }
        p
    }
}

/// 源 `ContainerClosePacket`（ContainerClosePacket.h）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContainerClosePacket {
    pub container_id: u8,
}

impl ContainerClosePacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::CONTAINERCLOSE);
        bs.write_u8(self.container_id);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_u8() {
            p.container_id = v;
        }
        p
    }
}

/// 源 `ContainerSetDataPacket`（ContainerSetDataPacket.h）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContainerSetDataPacket {
    pub container_id: u8,
    pub id: i16,
    pub value: i16,
}

impl ContainerSetDataPacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::CONTAINERSETDATA);
        bs.write_u8(self.container_id);
        bs.write_i16(self.id);
        bs.write_i16(self.value);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_u8() {
            p.container_id = v;
        }
        if let Some(v) = bs.read_i16() {
            p.id = v;
        }
        if let Some(v) = bs.read_i16() {
            p.value = v;
        }
        p
    }
}

/// 源 `ContainerSetSlotPacket`（ContainerSetSlotPacket.h:10-60）。
///
/// `set_type` 不参与序列化（源字段只在构造器设置；读侧保持默认 0）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerSetSlotPacket {
    pub set_type: u8,
    pub container_id: u8,
    pub slot: i16,
    pub item: ItemInstance,
}

impl Default for ContainerSetSlotPacket {
    fn default() -> Self {
        ContainerSetSlotPacket {
            set_type: container_set_type::SET,
            container_id: 0,
            slot: 0,
            item: ItemInstance::null(),
        }
    }
}

/// 源 `ContainerSetSlotPacket::SETTYPE_*` 常量。
pub mod container_set_type {
    pub const SET: u8 = 0;
    pub const ADD: u8 = 1;
    pub const TAKE: u8 = 5;
}

impl ContainerSetSlotPacket {
    /// 源 `write`（:41-47）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::CONTAINERSETSLOT);
        bs.write_u8(self.container_id);
        bs.write_i16(self.slot);
        packet_util::write_item_instance(&self.item, bs);
    }

    /// 源 `read`（:49-55）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_u8() {
            p.container_id = v;
        }
        if let Some(v) = bs.read_i16() {
            p.slot = v;
        }
        if let Some(item) = packet_util::read_item_instance(bs) {
            p.item = item;
        }
        p
    }
}

/// 源 `ContainerSetContentPacket`（ContainerSetContentPacket.h:7-48）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContainerSetContentPacket {
    pub container_id: u8,
    pub items: Vec<ItemInstance>,
}

impl ContainerSetContentPacket {
    /// 源 `write`（:23-30）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::CONTAINERSETCONTENT);
        bs.write_u8(self.container_id);
        bs.write_i16(self.items.len() as i16);
        for item in &self.items {
            packet_util::write_item_instance(item, bs);
        }
    }

    /// 源 `read`（:32-40）：`numItems` 个 item；源不校验数量（超大即读越界/内存增长）；
    /// Rust 逐项读到失败，失败项以空实例填充（差异登记）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_u8() {
            p.container_id = v;
        }
        if let Some(num_items) = bs.read_i16() {
            for _ in 0..num_items {
                p.items
                    .push(packet_util::read_item_instance(bs).unwrap_or(ItemInstance::null()));
            }
        }
        p
    }
}

/// 源 `ContainerAckPacket`（ContainerAckPacket.h）。
///
/// 注意 `accepted` 是 `bool`：线上是 **1 bit**（源 `Write(bool)` 特化）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContainerAckPacket {
    pub container_id: u8,
    pub uid: i16,
    pub accepted: bool,
}

impl ContainerAckPacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::CONTAINERACK);
        bs.write_u8(self.container_id);
        bs.write_i16(self.uid);
        bs.write_bool(self.accepted);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_u8() {
            p.container_id = v;
        }
        if let Some(v) = bs.read_i16() {
            p.uid = v;
        }
        if let Some(v) = bs.read_bool() {
            p.accepted = v;
        }
        p
    }
}

/// 源 `ChunkDataPacket::write` 的 `chunkData` 构造部分（ChunkDataPacket.h:45-73）。
///
/// 对每列（`updateMap` 256 项）：写 1 字节位图；位图上第 `set` 位为 1 的每个 y 段
/// 写 16 字节方块 ID（`colDataPosition + (set << 4)` 起）+ 8 字节元数据
/// （`(col + (set << 4)) >> 1` 起）。
pub fn encode_chunk_data(chunk: &mc_world::chunk::ChunkData, update_map: &[u8; 256]) -> BitStream {
    use mc_world::data_layer::{CHUNK_COLUMNS, CHUNK_WIDTH, LEVEL_HEIGHT};
    const SET_SHIFT: usize = 4;
    let set_size = (LEVEL_HEIGHT / 8) as usize;
    let mut out = BitStream::new();
    for (i, &update_bits) in update_map.iter().take(CHUNK_COLUMNS as usize).enumerate() {
        out.write_u8(update_bits);
        if update_bits > 0 {
            let col = ((i as i32 % CHUNK_WIDTH) << 11) | ((i as i32 / CHUNK_WIDTH) << 7);
            for set in 0..8usize {
                if (update_bits & (1 << set)) != 0 {
                    let start = (col + ((set << SET_SHIFT) as i32)) as usize;
                    out.write_aligned_bytes(&chunk.blocks[start..start + set_size]);
                    let dstart = start >> 1;
                    out.write_aligned_bytes(&chunk.data.data[dstart..dstart + (set_size >> 1)]);
                }
            }
        }
    }
    out
}

/// 源 `ChunkDataPacket`（ChunkDataPacket.h:12-90）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChunkDataPacket {
    pub x: i32,
    pub z: i32,
    /// 源 `RakNet::BitStream chunkData`。
    pub chunk_data: BitStream,
}

impl ChunkDataPacket {
    /// 源 `ChunkDataPacket(x, z, chunk)` + 其 `write` 内的 `chunkData` 构造。
    pub fn from_chunk(
        x: i32,
        z: i32,
        chunk: &mc_world::chunk::ChunkData,
        update_map: &[u8; 256],
    ) -> Self {
        ChunkDataPacket {
            x,
            z,
            chunk_data: encode_chunk_data(chunk, update_map),
        }
    }

    /// 源 `write`（ChunkDataPacket.h:37-78）：id + x + z + `Write(chunkData)`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::CHUNKDATA);
        bs.write_i32(self.x);
        bs.write_i32(self.z);
        let mut cd = self.chunk_data.clone();
        bs.write_bitstream(&mut cd);
    }

    /// 源 `read`（ChunkDataPacket.h:80-85）：x, z，然后把剩余未读位读入 `chunkData`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.x = v;
        }
        if let Some(v) = bs.read_i32() {
            p.z = v;
        }
        p.chunk_data = bs.read_bitstream();
        p
    }
}

/// 源 `StartGamePacket`（StartGamePacket.h:6-60）。
///
/// 源 `long levelSeed`：在 Windows/Android（MSVC/ARM32）上是 4 字节；
/// 本实现按主平台取 `i32`（差异登记：iOS 64 位 long 为 8 字节）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StartGamePacket {
    pub level_seed: i32,
    pub level_generator_version: i32,
    pub game_type: i32,
    pub entity_id: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl StartGamePacket {
    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::STARTGAME);
        bs.write_i32(self.level_seed);
        bs.write_i32(self.level_generator_version);
        bs.write_i32(self.game_type);
        bs.write_i32(self.entity_id);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
    }

    /// 源 `read`。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.level_seed = v;
        }
        if let Some(v) = bs.read_i32() {
            p.level_generator_version = v;
        }
        if let Some(v) = bs.read_i32() {
            p.game_type = v;
        }
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        p
    }
}

/// 源 `PlaceBlockPacket`（PlaceBlockPacket.h:6-55）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaceBlockPacket {
    pub entity_id: i32,
    pub x: i32,
    pub z: i32,
    pub y: u8,
    pub facing: u8,
    pub block_id: u8,
    pub block_data: u8,
}

impl PlaceBlockPacket {
    /// 源 `write`（:25-36）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::PLACEBLOCK);
        bs.write_i32(self.entity_id);
        bs.write_i32(self.x);
        bs.write_i32(self.z);
        bs.write_u8(self.y);
        bs.write_u8(self.facing);
        bs.write_u8(self.block_id);
        bs.write_u8(self.block_data);
    }

    /// 源 `read`（:38-48）。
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
        if let Some(v) = bs.read_u8() {
            p.facing = v;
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

/// 源 `UseItemPacket`（UseItemPacket.h:6-75）。
///
/// `item` 不参与序列化（源 write 只写 itemId/itemData）。
#[derive(Debug, Clone, PartialEq)]
pub struct UseItemPacket {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub face: i32,
    pub click_x: f32,
    pub click_y: f32,
    pub click_z: f32,
    pub entity_id: i32,
    pub item_id: i16,
    pub item_data: u8,
    pub item: ItemInstance,
}

impl Default for UseItemPacket {
    fn default() -> Self {
        UseItemPacket {
            x: 0,
            y: 0,
            z: 0,
            face: 0,
            click_x: 0.0,
            click_y: 0.0,
            click_z: 0.0,
            entity_id: 0,
            item_id: 0,
            item_data: 0,
            item: ItemInstance::null(),
        }
    }
}

impl UseItemPacket {
    /// 源 `write`（:36-49）：x,y,z,face,itemId,itemData,entityId,clickX,clickY,clickZ。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::USEITEM);
        bs.write_i32(self.x);
        bs.write_i32(self.y);
        bs.write_i32(self.z);
        bs.write_i32(self.face);
        bs.write_i16(self.item_id);
        bs.write_u8(self.item_data);
        bs.write_i32(self.entity_id);
        bs.write_f32(self.click_x);
        bs.write_f32(self.click_y);
        bs.write_f32(self.click_z);
    }

    /// 源 `read`（:51-62）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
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
        if let Some(v) = bs.read_i16() {
            p.item_id = v;
        }
        if let Some(v) = bs.read_u8() {
            p.item_data = v;
        }
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_f32() {
            p.click_x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.click_y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.click_z = v;
        }
        // 源 UseItemPacket.h:74-76：read 末尾由 itemId/itemData 构造 item。
        p.item = ItemInstance::new(
            p.item_id as i32,
            if p.item_id == 0 && p.item_data == 0 {
                0
            } else {
                1
            },
            p.item_data as i32,
        );
        p
    }
}

/// 源 `SendInventoryPacket`（SendInventoryPacket.h:6-64）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SendInventoryPacket {
    pub entity_id: i32,
    pub extra: u8,
    pub num_items: i16,
    pub items: Vec<ItemInstance>,
}

impl SendInventoryPacket {
    /// 源 `ExtraDrop`（:59）。
    pub const EXTRA_DROP: u8 = 1;
    /// 源 `NumArmorItems`（:60）。
    pub const NUM_ARMOR_ITEMS: i32 = 4;

    /// 源 `write`（:33-44）：inventory（前 `num_items` 个）+ armor（后 4 个）。
    /// 源对 `items` 越界是 UB；Rust 缺失项写空实例（差异登记）。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::SENDINVENTORY);
        bs.write_i32(self.entity_id);
        bs.write_u8(self.extra);
        bs.write_i16(self.num_items);
        let get = |idx: i32| {
            if idx < 0 {
                ItemInstance::null()
            } else {
                self.items
                    .get(idx as usize)
                    .copied()
                    .unwrap_or_else(ItemInstance::null)
            }
        };
        for i in 0..self.num_items.max(0) {
            packet_util::write_item_instance(&get(i as i32), bs);
        }
        for i in 0..Self::NUM_ARMOR_ITEMS {
            packet_util::write_item_instance(&get(i + self.num_items as i32), bs);
        }
    }

    /// 源 `read`（:46-56）：共 `numItems + NumArmorItems` 项。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.entity_id = v;
        }
        if let Some(v) = bs.read_u8() {
            p.extra = v;
        }
        if let Some(v) = bs.read_i16() {
            p.num_items = v;
        }
        let total = p.num_items as i32 + Self::NUM_ARMOR_ITEMS;
        for _ in 0..total {
            p.items
                .push(packet_util::read_item_instance(bs).unwrap_or(ItemInstance::null()));
        }
        p
    }
}

/// 源 `TeleportEntityPacket`（TeleportEntityPacket.h）。
///
/// 注：源 `MinecraftPackets::createPacket` 里该项被注释掉（Packet.cpp:62-64），
/// 但类本身有完整 codec；此处照实移植。读侧 `yRot` 同样用 `Rot_degreesToChar(ry)`（源原文）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TeleportEntityPacket {
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    /// 源 `char cause`。
    pub cause: i8,
}

impl TeleportEntityPacket {
    /// 源 `WANT_RESPAWN`。
    pub const WANT_RESPAWN: i32 = 1;

    /// 源 `write`。
    pub fn write(&self, bs: &mut BitStream) {
        bs.write_u8(ID_USER_PACKET_ENUM + packet_id::TELEPORTENTITY);
        bs.write_i32(self.id);
        bs.write_f32(self.x);
        bs.write_f32(self.y);
        bs.write_f32(self.z);
        bs.write_i8(packet_util::rot_degrees_to_char(self.y_rot));
        bs.write_i8(packet_util::rot_degrees_to_char(self.x_rot));
        bs.write_i8(self.cause);
    }

    /// 源 `read`：先 ry 后 rx，然后 cause；`yRot = Rot_degreesToChar(ry)`（源 bug 原文）。
    pub fn read(bs: &mut BitStream) -> Self {
        let mut p = Self::default();
        if let Some(v) = bs.read_i32() {
            p.id = v;
        }
        if let Some(v) = bs.read_f32() {
            p.x = v;
        }
        if let Some(v) = bs.read_f32() {
            p.y = v;
        }
        if let Some(v) = bs.read_f32() {
            p.z = v;
        }
        let ry = bs.read_i8();
        let rx = bs.read_i8();
        if let Some(v) = bs.read_i8() {
            p.cause = v;
        }
        if let Some(ry) = ry {
            p.y_rot = packet_util::rot_degrees_to_char(ry as f32) as f32;
        }
        if let Some(rx) = rx {
            p.x_rot = packet_util::rot_char_to_degrees(rx);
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
