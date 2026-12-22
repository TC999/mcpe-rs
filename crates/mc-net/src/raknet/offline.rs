//! 源 `raknet/RakPeer.cpp` `ProcessOfflineNetworkPacket`（:4149-4296）离线消息子集
//! （PORT-NET-012，L0 golden）。
//!
//! 只移植与协议字节布局相关的纯函数部分（不涉及 RakPeer 的内部队列/插件/安全层）：
//! - 离线消息识别（:4181-4225）；
//! - `ID_UNCONNECTED_PING` / `ID_UNCONNECTED_PING_OPEN_CONNECTIONS` → `ID_UNCONNECTED_PONG`
//!   回应（:4233-4270）；
//! - `ID_UNCONNECTED_PONG` 交付给 producer 的包构造（:4273-4295）。
//!
//! 源常量：
//! - `OFFLINE_MESSAGE_DATA_ID`（RakPeer.cpp:127）16 字节；
//! - `MAX_OFFLINE_DATA_LENGTH`（:119）= 400；
//! - `__GET_TIME_64BIT` 默认 1（RakNetDefines.h:13）→ `Time = u64`、`TimeMS = u32`；
//! - `RakNetGUID::size()` = 8。

use crate::bitstream::BitStream;
use crate::raknet_instance::message_id;
use crate::raknet_instance::SystemAddress;

/// 源 `OFFLINE_MESSAGE_DATA_ID`（RakPeer.cpp:127）。
pub const OFFLINE_MESSAGE_DATA_ID: [u8; 16] = [
    0x00, 0xFF, 0xFF, 0x00, 0xFE, 0xFE, 0xFE, 0xFE, 0xFD, 0xFD, 0xFD, 0xFD, 0x12, 0x34, 0x56, 0x78,
];

/// 源 `MAX_OFFLINE_DATA_LENGTH`（RakPeer.cpp:119）。
pub const MAX_OFFLINE_DATA_LENGTH: usize = 400;

/// 源 `sizeof(RakNet::Time)`（`__GET_TIME_64BIT == 1` → `u64`）。
pub const SIZE_OF_TIME: usize = 8;
/// 源 `sizeof(RakNet::TimeMS)`（`u32`）。
pub const SIZE_OF_TIME_MS: usize = 4;
/// 源 `RakNetGUID::size()`。
pub const RAKNET_GUID_SIZE: usize = 8;

/// 源 `ProcessOfflineNetworkPacket` 开头的离线消息判定（RakPeer.cpp:4181-4225）。
///
/// 注意：源对 `ID_UNCONNECTED_PONG` 的长度下限写的是 `sizeof(TimeMS)`(4) 而 memcmp 偏移用的是
/// `sizeof(Time)`(8)，即长度 29..32 时会读到逻辑长度之外（UB）；Rust 在该区间返回 false（差异登记）。
pub fn is_offline_message(data: &[u8]) -> bool {
    let length = data.len();
    if length <= 2 {
        return true;
    }
    let id = data[0];
    let offline = OFFLINE_MESSAGE_DATA_ID;
    let eq_at = |offset: usize| -> bool {
        data.get(offset..offset + offline.len())
            .is_some_and(|s| s == offline)
    };
    if (id == message_id::ID_UNCONNECTED_PING
        || id == message_id::ID_UNCONNECTED_PING_OPEN_CONNECTIONS)
        && length == 1 + SIZE_OF_TIME + offline.len()
    {
        return eq_at(1 + SIZE_OF_TIME);
    }
    if id == message_id::ID_UNCONNECTED_PONG
        && length >= 1 + SIZE_OF_TIME_MS + RAKNET_GUID_SIZE + offline.len()
    {
        return eq_at(1 + SIZE_OF_TIME + RAKNET_GUID_SIZE);
    }
    if id == message_id::ID_OUT_OF_BAND_INTERNAL && length >= 1 + RAKNET_GUID_SIZE + offline.len() {
        return eq_at(1 + RAKNET_GUID_SIZE);
    }
    if (id == message_id::ID_OPEN_CONNECTION_REPLY_1
        || id == message_id::ID_OPEN_CONNECTION_REPLY_2
        || id == message_id::ID_OPEN_CONNECTION_REQUEST_1
        || id == message_id::ID_OPEN_CONNECTION_REQUEST_2
        || id == message_id::ID_CONNECTION_ATTEMPT_FAILED
        || id == message_id::ID_NO_FREE_INCOMING_CONNECTIONS
        || id == message_id::ID_CONNECTION_BANNED
        || id == message_id::ID_ALREADY_CONNECTED
        || id == message_id::ID_IP_RECENTLY_CONNECTED)
        && length >= 1 + RAKNET_GUID_SIZE + offline.len()
    {
        return eq_at(1);
    }
    if id == message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION
        && length == 2 + RAKNET_GUID_SIZE + offline.len()
    {
        return eq_at(2);
    }
    false
}

/// 源 `ID_UNCONNECTED_PING/PING_OPEN_CONNECTIONS` 分支的回应（RakPeer.cpp:4233-4270）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingResponse {
    /// 回发的 `ID_UNCONNECTED_PONG` 字节。
    pub pong: Vec<u8>,
    /// 同时上送 producer 的单字节包：`data[0] = 收到的请求 ID`（源 AllocPacket(1)）。
    pub delivered_id: u8,
}

/// 源 `ID_UNCONNECTED_PING` / `ID_UNCONNECTED_PING_OPEN_CONNECTIONS` → `ID_UNCONNECTED_PONG`。
///
/// 条件：`data[0]` 为两者之一且 `length == 1 + Time + 16`；
/// `ID_UNCONNECTED_PING` 总是响应，`..._OPEN_CONNECTIONS` 仅当 `allow_incoming_connections`。
/// 响应：`ID_UNCONNECTED_PONG` + `sendPingTime(Time=u64)` + `myGuid(u64)` +
/// 16 字节 `OFFLINE_MESSAGE_DATA_ID` + `offline_ping_response` 字节。
pub fn unconnected_ping_response(
    data: &[u8],
    my_guid: u64,
    offline_ping_response: &[u8],
    allow_incoming_connections: bool,
) -> Option<PingResponse> {
    let id = *data.first()?;
    if (id != message_id::ID_UNCONNECTED_PING
        && id != message_id::ID_UNCONNECTED_PING_OPEN_CONNECTIONS)
        || data.len() != 1 + SIZE_OF_TIME + OFFLINE_MESSAGE_DATA_ID.len()
    {
        return None;
    }
    if id != message_id::ID_UNCONNECTED_PING && !allow_incoming_connections {
        return None;
    }
    let mut bs = BitStream::from_data(data);
    bs.read_u8()?;
    let send_ping_time = bs.read_u64()?;

    let mut out = BitStream::new();
    out.write_u8(message_id::ID_UNCONNECTED_PONG);
    out.write_u64(send_ping_time);
    out.write_u64(my_guid);
    out.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
    out.write_aligned_bytes(offline_ping_response);
    Some(PingResponse {
        pong: out.data().to_vec(),
        delivered_id: id,
    })
}

/// 源 `ID_UNCONNECTED_PONG` 分支的交付结果（RakPeer.cpp:4273-4295）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PongDelivery {
    /// 源 `bsIn.Read(packet->guid)`。
    pub guid: u64,
    /// 交付给 producer 的包字节：`ID_UNCONNECTED_PONG` + `pingMS(u32)` + 负载尾部
    /// （跳过 16 字节 offline id 之后的字节）。
    pub data: Vec<u8>,
}

/// 源 `ProcessOfflineNetworkPacket` 的 `ID_UNCONNECTED_PONG` 交付分支（:4273-4295）。
///
/// 条件：`data[0] == ID_UNCONNECTED_PONG`、
/// `length >= 1 + TimeMS + 8 + 16`、`length < 1 + Time + 8 + 16 + 400`。
/// 源对长度 29..32 的 `WriteAlignedBytes(data+33, length-33)` 是无符号下溢 UB；
/// Rust 要求 `length >= 1 + Time + 8 + 16` 才处理（差异登记）。
pub fn unconnected_pong_delivery(data: &[u8]) -> Option<PongDelivery> {
    if data.first() != Some(&message_id::ID_UNCONNECTED_PONG) {
        return None;
    }
    let length = data.len();
    if length < 1 + SIZE_OF_TIME_MS + RAKNET_GUID_SIZE + OFFLINE_MESSAGE_DATA_ID.len() {
        return None;
    }
    if length
        >= 1 + SIZE_OF_TIME
            + RAKNET_GUID_SIZE
            + OFFLINE_MESSAGE_DATA_ID.len()
            + MAX_OFFLINE_DATA_LENGTH
    {
        return None;
    }
    let tail_start = 1 + SIZE_OF_TIME + RAKNET_GUID_SIZE + OFFLINE_MESSAGE_DATA_ID.len();
    if length < tail_start {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    let ping = bs.read_u64()?;
    let guid = bs.read_u64()?;
    let mut out = BitStream::new();
    out.write_u8(message_id::ID_UNCONNECTED_PONG);
    out.write_u32(ping as u32);
    out.write_aligned_bytes(&data[tail_start..]);
    Some(PongDelivery {
        guid,
        data: out.data().to_vec(),
    })
}

/// 源 `ProcessOfflineNetworkPacket` 的 `ID_OUT_OF_BAND_INTERNAL` 交付分支（RakPeer.cpp:4297-4326）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutOfBandDelivery {
    /// 源 `bs2.Read(packet->guid)`（data[1..9]）。
    pub guid: u64,
    /// 是否命中 `data[25] == ID_ADVERTISE_SYSTEM` 的重写分支。
    pub is_advertise: bool,
    /// 交付给 producer 的包数据。
    pub data: Vec<u8>,
}

/// 源 `ProcessOfflineNetworkPacket` :4297-4326 的 `ID_OUT_OF_BAND_INTERNAL` 交付包构造。
///
/// 条件：`data[0] == ID_OUT_OF_BAND_INTERNAL` 且 `length < 400 + 16 + 1 + 8 (= 425)`。
/// `dataLength = length - 16 - 8 - 1`；`guid = data[1..9]`；
/// 若 `data[25] == ID_ADVERTISE_SYSTEM` → `[ID_ADVERTISE_SYSTEM] + data[26..26+dataLength-1]`（共 dataLength 字节），
/// 否则 `[ID_OUT_OF_BAND_INTERNAL] + data[25..25+dataLength]`（共 dataLength+1 字节）。
///
/// 源对 `length < 25`（dataLength 无符号下溢）与 `dataLength == 0`（读 `data[25]` 越界）为 UB；
/// Rust 返回 `None`（安全差异）。
pub fn out_of_band_delivery(data: &[u8]) -> Option<OutOfBandDelivery> {
    if data.first() != Some(&message_id::ID_OUT_OF_BAND_INTERNAL) {
        return None;
    }
    let length = data.len();
    let payload_offset = OFFLINE_MESSAGE_DATA_ID.len() + RAKNET_GUID_SIZE + 1; // 25
    if length >= MAX_OFFLINE_DATA_LENGTH + OFFLINE_MESSAGE_DATA_ID.len() + 1 + RAKNET_GUID_SIZE {
        return None;
    }
    let data_length = length.checked_sub(payload_offset)?;
    if data_length == 0 {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    let guid = bs.read_u64()?;
    let flag = data[payload_offset];
    let mut out = Vec::new();
    if flag == message_id::ID_ADVERTISE_SYSTEM {
        let tail = data.get(payload_offset + 1..payload_offset + data_length)?;
        out.push(message_id::ID_ADVERTISE_SYSTEM);
        out.extend_from_slice(tail);
        Some(OutOfBandDelivery {
            guid,
            is_advertise: true,
            data: out,
        })
    } else {
        let tail = data.get(payload_offset..payload_offset + data_length)?;
        out.push(message_id::ID_OUT_OF_BAND_INTERNAL);
        out.extend_from_slice(tail);
        Some(OutOfBandDelivery {
            guid,
            is_advertise: false,
            data: out,
        })
    }
}

/// 源 `RequestedConnectionStruct::actionToTake`（RakPeer.h:798）`CONNECT = 1`。
pub const REQUESTED_CONNECTION_CONNECT: u8 = 1;

/// 源 `RakPeer::RequestedConnectionStruct` 的最小模型（本卡仅用 `actionToTake` 与 `systemAddress`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestedConnection {
    pub action_to_take: u8,
    pub system_address: SystemAddress,
}

/// 源 `ProcessOfflineNetworkPacket` :4659-4710 的连接失败类消息分支结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionFailureDelivery {
    /// 投递单字节包 `packet->data[0] = data[0]`。
    pub id: u8,
    /// `bs.Read(guid)`。
    pub guid: u64,
}

/// 源 `ProcessOfflineNetworkPacket` :4659-4710：
///
/// 命中 `ID_CONNECTION_ATTEMPT_FAILED / ID_NO_FREE_INCOMING_CONNECTIONS / ID_CONNECTION_BANNED /
/// ID_ALREADY_CONNECTED / ID_INVALID_PASSWORD / ID_IP_RECENTLY_CONNECTED /
/// ID_INCOMPATIBLE_PROTOCOL_VERSION` 时：`bs.IgnoreBytes(1)`（ID）、`IgnoreBytes(16)`（offline id）、
/// （`ID_INCOMPATIBLE_PROTOCOL_VERSION` 时 `IgnoreBytes(1)`）、`Read(guid)`；
/// 在 `requested_connections` 中查找 `action_to_take == CONNECT && system_address == system_address`
/// 的首项并移除；找到 → 返回投递（id/guid），否则 `None`（队列不变）。
pub fn connection_attempt_failure(
    data: &[u8],
    system_address: SystemAddress,
    requested_connections: &mut Vec<RequestedConnection>,
) -> Option<ConnectionFailureDelivery> {
    let id = *data.first()?;
    let matched = matches!(
        id,
        message_id::ID_CONNECTION_ATTEMPT_FAILED
            | message_id::ID_NO_FREE_INCOMING_CONNECTIONS
            | message_id::ID_CONNECTION_BANNED
            | message_id::ID_ALREADY_CONNECTED
            | message_id::ID_INVALID_PASSWORD
            | message_id::ID_IP_RECENTLY_CONNECTED
            | message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION
    );
    if !matched {
        return None;
    }
    let mut bs = BitStream::from_data(data);
    bs.read_u8()?; // IgnoreBytes(sizeof(MessageID))
    bs.read_aligned_bytes(OFFLINE_MESSAGE_DATA_ID.len())?; // IgnoreBytes(16)
    if id == message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION {
        bs.read_u8()?; // IgnoreBytes(1)
    }
    let guid = bs.read_u64()?;
    let pos = requested_connections.iter().position(|r| {
        r.action_to_take == REQUESTED_CONNECTION_CONNECT && r.system_address == system_address
    })?;
    requested_connections.remove(pos);
    Some(ConnectionFailureDelivery { id, guid })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ping_request(id: u8, time: u64) -> Vec<u8> {
        let mut bs = BitStream::new();
        bs.write_u8(id);
        bs.write_u64(time);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        bs.data().to_vec()
    }

    #[test]
    fn is_offline_message_short_packets() {
        assert!(is_offline_message(&[]));
        assert!(is_offline_message(&[1]));
        assert!(is_offline_message(&[1, 2]));
        assert!(!is_offline_message(&[message_id::ID_CONNECTION_LOST, 0, 0]));
    }

    #[test]
    fn is_offline_message_unconnected_ping() {
        let req = ping_request(message_id::ID_UNCONNECTED_PING, 0x0102030405060708);
        assert_eq!(req.len(), 25);
        assert!(is_offline_message(&req));
        let mut bad = req.clone();
        bad[24] ^= 0xff;
        assert!(!is_offline_message(&bad));
        assert!(!is_offline_message(&req[..24]), "长度不符不识别");
    }

    #[test]
    fn unconnected_ping_response_builds_pong_and_respects_allow() {
        let req = ping_request(message_id::ID_UNCONNECTED_PING, 0x1122334455667788);
        let r = unconnected_ping_response(&req, 0x99aabbccddeeff00, b"data", false)
            .expect("PING 总响应");
        assert_eq!(r.delivered_id, message_id::ID_UNCONNECTED_PING);
        let mut exp = BitStream::new();
        exp.write_u8(message_id::ID_UNCONNECTED_PONG);
        exp.write_u64(0x1122334455667788);
        exp.write_u64(0x99aabbccddeeff00);
        exp.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        exp.write_aligned_bytes(b"data");
        assert_eq!(r.pong, exp.data().to_vec());

        // OPEN_CONNECTIONS：allow=false → 不响应；allow=true → 响应
        let req2 = ping_request(message_id::ID_UNCONNECTED_PING_OPEN_CONNECTIONS, 7);
        assert!(unconnected_ping_response(&req2, 1, b"", false).is_none());
        let r2 = unconnected_ping_response(&req2, 1, b"", true).expect("allow=true");
        assert_eq!(
            r2.delivered_id,
            message_id::ID_UNCONNECTED_PING_OPEN_CONNECTIONS
        );

        // 长度不符 / 其他 id → None
        assert!(unconnected_ping_response(&req[..24], 1, b"", true).is_none());
        assert!(unconnected_ping_response(&ping_request(99, 1), 1, b"", true).is_none());
    }

    #[test]
    fn unconnected_pong_delivery_truncates_time_to_ms() {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_UNCONNECTED_PONG);
        bs.write_u64(0x0000_0001_0000_002A);
        bs.write_u64(0x0102030405060708);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        bs.write_aligned_bytes(b"MCCPP;Demo;X");
        let pong = bs.data().to_vec();
        let d = unconnected_pong_delivery(&pong).expect("有效 pong");
        assert_eq!(d.guid, 0x0102030405060708);
        let mut exp = BitStream::new();
        exp.write_u8(message_id::ID_UNCONNECTED_PONG);
        exp.write_u32(0x0000_002A);
        exp.write_aligned_bytes(b"MCCPP;Demo;X");
        assert_eq!(d.data, exp.data().to_vec());

        // 长度低于 33 → None（源 UB 区间）
        assert!(unconnected_pong_delivery(&pong[..32]).is_none());
        // 超长（>= 33 + 400）→ None
        let mut big = pong.clone();
        big.resize(
            1 + SIZE_OF_TIME
                + RAKNET_GUID_SIZE
                + OFFLINE_MESSAGE_DATA_ID.len()
                + MAX_OFFLINE_DATA_LENGTH,
            0,
        );
        assert!(unconnected_pong_delivery(&big).is_none());
    }

    #[test]
    fn offline_id_detection_for_pong_and_open_connection() {
        // 合法 pong（33+ 字节）
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_UNCONNECTED_PONG);
        bs.write_u64(1);
        bs.write_u64(2);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        let pong = bs.data().to_vec();
        assert!(is_offline_message(&pong));
        // 29..32 长度区间：源 UB；Rust 返回 false
        assert!(!is_offline_message(&pong[..32]));
        // open connection request 1：长度需 >= 1 + 8 + 16 == 25，offline id 在偏移 1
        let mut o = BitStream::new();
        o.write_u8(message_id::ID_OPEN_CONNECTION_REQUEST_1);
        o.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        o.write_aligned_bytes(&[0u8; 8]);
        assert_eq!(o.data().len(), 25);
        assert!(is_offline_message(o.data()));
        let mut o2 = o.data().to_vec();
        o2[3] = 0;
        assert!(!is_offline_message(&o2));
        // incompatible protocol version：长度必须恰为 2 + 8 + 16 == 26，offline id 在偏移 2
        let mut i = BitStream::new();
        i.write_u8(message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION);
        i.write_u8(message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION);
        i.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        i.write_aligned_bytes(&[0u8; 8]);
        assert_eq!(i.data().len(), 26);
        assert!(is_offline_message(i.data()));
        let mut bad = i.data().to_vec();
        bad[3] = 0; // offline id 的第二个字节 0xFF → 0
        assert!(!is_offline_message(&bad));
    }
    #[test]
    fn out_of_band_delivery_branches() {
        // 包：ID(13) + guid(8) + offline id(16) + payload
        let mut data = Vec::new();
        data.push(message_id::ID_OUT_OF_BAND_INTERNAL);
        data.extend_from_slice(&0x0102_0304_0506_0708u64.to_be_bytes());
        data.extend_from_slice(&OFFLINE_MESSAGE_DATA_ID);
        data.extend_from_slice(&[0xAA, 0xBB]); // payload，data[25]=0xAA 非 advertise
        let r = out_of_band_delivery(&data).expect("oob");
        assert_eq!(r.guid, 0x0102_0304_0506_0708);
        assert!(!r.is_advertise);
        assert_eq!(
            r.data,
            vec![message_id::ID_OUT_OF_BAND_INTERNAL, 0xAA, 0xBB]
        );

        let mut adv = Vec::new();
        adv.push(message_id::ID_OUT_OF_BAND_INTERNAL);
        adv.extend_from_slice(&0x1122_3344_5566_7788u64.to_be_bytes());
        adv.extend_from_slice(&OFFLINE_MESSAGE_DATA_ID);
        adv.extend_from_slice(&[message_id::ID_ADVERTISE_SYSTEM, 0xCC, 0xDD]);
        let r = out_of_band_delivery(&adv).expect("adv");
        assert!(r.is_advertise);
        assert_eq!(r.data, vec![message_id::ID_ADVERTISE_SYSTEM, 0xCC, 0xDD]);

        // 长度 425（>= 400+16+1+8）→ None；长度 < 25 或 dataLength==0 → None（源 UB）
        let mut too_long = vec![message_id::ID_OUT_OF_BAND_INTERNAL];
        too_long.resize(425, 0);
        assert!(out_of_band_delivery(&too_long).is_none());
        let mut short = vec![message_id::ID_OUT_OF_BAND_INTERNAL];
        short.resize(20, 0);
        assert!(out_of_band_delivery(&short).is_none());
        let mut exactly25 = vec![message_id::ID_OUT_OF_BAND_INTERNAL];
        exactly25.resize(25, 0);
        assert!(out_of_band_delivery(&exactly25).is_none());
        // 非 OOB id
        assert!(out_of_band_delivery(&[message_id::ID_UNCONNECTED_PING]).is_none());
    }

    #[test]
    fn connection_attempt_failure_removes_matching_entry() {
        let addr = |v: u32| SystemAddress {
            binary_address: v,
            port: 0,
        };
        let mut queue = vec![
            RequestedConnection {
                action_to_take: 1,
                system_address: addr(100),
            },
            RequestedConnection {
                action_to_take: 1,
                system_address: addr(200),
            },
            RequestedConnection {
                action_to_take: 2,
                system_address: addr(100),
            },
            RequestedConnection {
                action_to_take: 1,
                system_address: addr(100),
            },
        ];
        let mut data = Vec::new();
        data.push(message_id::ID_CONNECTION_ATTEMPT_FAILED);
        data.extend_from_slice(&OFFLINE_MESSAGE_DATA_ID);
        data.extend_from_slice(&0x1122_3344_5566_7788u64.to_be_bytes());
        let r = connection_attempt_failure(&data, addr(100), &mut queue).expect("cf");
        assert_eq!(r.id, message_id::ID_CONNECTION_ATTEMPT_FAILED);
        assert_eq!(r.guid, 0x1122_3344_5566_7788);
        assert_eq!(queue.len(), 3);
        assert_eq!(queue[0].system_address, addr(200));
        // 再次命中 addr=100 的第二个 CONNECT
        let r2 = connection_attempt_failure(&data, addr(100), &mut queue).expect("cf2");
        assert_eq!(r2.id, message_id::ID_CONNECTION_ATTEMPT_FAILED);
        assert_eq!(queue.len(), 2);
        // 剩余 action=2 的 addr 100 不匹配 CONNECT
        assert!(connection_attempt_failure(&data, addr(100), &mut queue).is_none());
        assert_eq!(queue.len(), 2);
        // 非列表 id
        assert!(connection_attempt_failure(
            &[message_id::ID_UNCONNECTED_PING],
            addr(100),
            &mut queue
        )
        .is_none());
        // 数据不足
        assert!(connection_attempt_failure(
            &[message_id::ID_CONNECTION_ATTEMPT_FAILED],
            addr(200),
            &mut queue
        )
        .is_none());
        // INCOMPATIBLE_PROTOCOL_VERSION：多 1 字节
        let mut inc = Vec::new();
        inc.push(message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION);
        inc.extend_from_slice(&OFFLINE_MESSAGE_DATA_ID);
        inc.push(5);
        inc.extend_from_slice(&0xABu64.to_be_bytes());
        let r3 = connection_attempt_failure(&inc, addr(200), &mut queue).expect("inc");
        assert_eq!(r3.id, message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION);
        assert_eq!(r3.guid, 0xAB);
    }
}
