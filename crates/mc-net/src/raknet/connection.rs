//! 源 `raknet/RakPeer.cpp` 连接管理消息线格式（PORT-NET-014，L0 golden）。
//!
//! 覆盖 `LIBCAT_SECURITY==0` 构建下的消息负载字节布局（可靠性层封装不在本卡）：
//! - `ID_CONNECTION_REQUEST`：发送（:4589-4616）与 `ParseConnectionRequestPacket` 解析（:3095-3186）；
//! - `ID_CONNECTION_REQUEST_ACCEPTED`：`OnConnectionRequest` 构造（:3188-3202）与解析（:5606-5642）；
//! - `ID_NEW_INCOMING_CONNECTION`：构造（:5666-5672）与解析（:5491-5512）；
//! - `ID_DISCONNECTION_NOTIFICATION`（:3205-3219）；
//! - `ID_CONNECTED_PING` / `ID_CONNECTED_PONG`（:5539-5573）；
//! - `ID_INVALID_PASSWORD`（:3169-3179，连接态直发，无 OFFLINE_ID）。

use crate::bitstream::BitStream;
use crate::raknet::offline_handshake::{read_system_address, write_system_address};
use crate::raknet_instance::message_id;
use crate::raknet_instance::SystemAddress;

/// 源 `MAXIMUM_NUMBER_OF_INTERNAL_IDS`（RakNetDefines.h:66）= 10。
pub const MAXIMUM_NUMBER_OF_INTERNAL_IDS: usize = 10;

/// 源 `ID_CONNECTION_REQUEST` 的发送构造（RakPeer.cpp:4589-4616，`LIBCAT_SECURITY==0`）：
/// `id + myGuid(u64) + Time(now, u64) + doSecurity(uchar=0) + [password 原始字节]`。
pub fn build_connection_request(guid: u64, timestamp: u64, password: &[u8]) -> Vec<u8> {
    let mut bs = BitStream::new();
    bs.write_u8(message_id::ID_CONNECTION_REQUEST);
    bs.write_u64(guid);
    bs.write_u64(timestamp);
    bs.write_u8(0); // 源 #else 分支：temp.Write((unsigned char)0)
    bs.write_aligned_bytes(password);
    bs.data().to_vec()
}

/// 源 `ParseConnectionRequestPacket` 的解析结果（RakPeer.cpp:3095-3186，无安全层）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionRequest {
    pub guid: u64,
    pub incoming_timestamp: u64,
    pub do_security: bool,
    /// `bs.GetReadOffset()` 之后的剩余字节（源 password = data + BITS_TO_BYTES(readOffset)）。
    pub password: Vec<u8>,
}

/// 源 `ParseConnectionRequestPacket`：`IgnoreBytes(1); Read(guid); Read(incomingTimestamp);
/// Read(doSecurity)`，剩余字节为 password。
pub fn parse_connection_request(data: &[u8]) -> Option<ConnectionRequest> {
    if data.first() != Some(&message_id::ID_CONNECTION_REQUEST) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    let guid = bs.read_u64()?;
    let incoming_timestamp = bs.read_u64()?;
    let do_security = bs.read_u8()? != 0;
    // 读指针 = 1(id) + 8(guid) + 8(time) + 1(doSecurity) = 18 字节
    let password = data.get(18..)?.to_vec();
    Some(ConnectionRequest {
        guid,
        incoming_timestamp,
        do_security,
        password,
    })
}

/// 源 `ParseConnectionRequestPacket` 的密码校验（RakPeer.cpp:3167-3180）：
/// `incomingPasswordLength != passwordLength || memcmp(...) != 0` → 发 `ID_INVALID_PASSWORD`。
pub fn connection_request_password_ok(request: &ConnectionRequest, expected: &[u8]) -> bool {
    request.password == expected
}

/// 源 `OnConnectionRequest`（RakPeer.cpp:3188-3202）：
/// `ID_CONNECTION_REQUEST_ACCEPTED + peerAddress(SystemAddress) + systemIndex(u16) +
/// ipList[10](SystemAddress) + incomingTimestamp(Time u64) + now(Time u64)`。
pub fn build_connection_request_accepted(
    peer_address: SystemAddress,
    system_index: u16,
    internal_ids: &[SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    incoming_timestamp: u64,
    now_ms: u64,
) -> Vec<u8> {
    let mut bs = BitStream::new();
    bs.write_u8(message_id::ID_CONNECTION_REQUEST_ACCEPTED);
    write_system_address(&mut bs, peer_address);
    bs.write_u16(system_index);
    for id in internal_ids {
        write_system_address(&mut bs, *id);
    }
    bs.write_u64(incoming_timestamp);
    bs.write_u64(now_ms);
    bs.data().to_vec()
}

/// 源 `ID_CONNECTION_REQUEST_ACCEPTED` 的客户端解析字段（RakPeer.cpp:5631-5642）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionRequestAccepted {
    /// 源 `externalID`（服务器看到的本机外部地址）。
    pub external_address: SystemAddress,
    /// 源 `SystemIndex systemIndex`（unsigned short）。
    pub system_index: u16,
    pub internal_ids: [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    pub send_ping_time: u64,
    pub send_pong_time: u64,
}

/// 源 `RakPeer.cpp:5606-5642`：`IgnoreBits(8); Read(externalID: SystemAddress);
/// Read(systemIndex: u16); 10× Read(internalId); Read(sendPingTime); Read(sendPongTime)`。
pub fn parse_connection_request_accepted(data: &[u8]) -> Option<ConnectionRequestAccepted> {
    if data.first() != Some(&message_id::ID_CONNECTION_REQUEST_ACCEPTED) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    let external_address = read_system_address(&mut bs)?;
    let system_index = bs.read_u16()?;
    let mut internal_ids = [SystemAddress::default(); MAXIMUM_NUMBER_OF_INTERNAL_IDS];
    for slot in internal_ids.iter_mut() {
        *slot = read_system_address(&mut bs)?;
    }
    let send_ping_time = bs.read_u64()?;
    let send_pong_time = bs.read_u64()?;
    Some(ConnectionRequestAccepted {
        external_address,
        system_index,
        internal_ids,
        send_ping_time,
        send_pong_time,
    })
}

/// 源 `RakPeer.cpp:5666-5672` 的 `ID_NEW_INCOMING_CONNECTION` 构造：
/// `id + systemAddress(SystemAddress) + ipList[10](SystemAddress) + sendPongTime(Time u64) +
/// now(Time u64)`。
pub fn build_new_incoming_connection(
    peer_address: SystemAddress,
    internal_ids: &[SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    send_pong_time: u64,
    now_ms: u64,
) -> Vec<u8> {
    let mut bs = BitStream::new();
    bs.write_u8(message_id::ID_NEW_INCOMING_CONNECTION);
    write_system_address(&mut bs, peer_address);
    for id in internal_ids {
        write_system_address(&mut bs, *id);
    }
    bs.write_u64(send_pong_time);
    bs.write_u64(now_ms);
    bs.data().to_vec()
}

/// 源 `RakPeer.cpp:5491-5512` 的 `ID_NEW_INCOMING_CONNECTION` 解析字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewIncomingConnection {
    pub address: SystemAddress,
    pub internal_ids: [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    pub send_ping_time: u64,
    pub send_pong_time: u64,
}

/// 源 `RakPeer.cpp:5501-5512`：`IgnoreBits(8); Read(bsSystemAddress); 10× Read(internal);
/// Read(sendPingTime); Read(sendPongTime)`。
pub fn parse_new_incoming_connection(data: &[u8]) -> Option<NewIncomingConnection> {
    if data.first() != Some(&message_id::ID_NEW_INCOMING_CONNECTION) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    let address = read_system_address(&mut bs)?;
    let mut internal_ids = [SystemAddress::default(); MAXIMUM_NUMBER_OF_INTERNAL_IDS];
    for slot in internal_ids.iter_mut() {
        *slot = read_system_address(&mut bs)?;
    }
    let send_ping_time = bs.read_u64()?;
    let send_pong_time = bs.read_u64()?;
    Some(NewIncomingConnection {
        address,
        internal_ids,
        send_ping_time,
        send_pong_time,
    })
}

/// 源 `NotifyAndFlagForShutdown`（RakPeer.cpp:3205-3219）：`Write((MessageID)ID_DISCONNECTION_NOTIFICATION)`
/// —— 仅 1 字节（MessageID 是 unsigned char，`RakNetTypes.h:87`）。
pub fn build_disconnection_notification() -> Vec<u8> {
    vec![message_id::ID_DISCONNECTION_NOTIFICATION]
}

/// 源 `RakPeer.cpp:5556-5561` 的 `ID_CONNECTED_PING`：`id + sendPingTime(Time u64)`。
pub fn build_connected_ping(send_ping_time: u64) -> Vec<u8> {
    let mut bs = BitStream::new();
    bs.write_u8(message_id::ID_CONNECTED_PING);
    bs.write_u64(send_ping_time);
    bs.data().to_vec()
}

/// 源 `RakPeer.cpp:5556-5561`：要求 `byteSize == 1 + Time`，返回 `sendPingTime`。
pub fn parse_connected_ping(data: &[u8]) -> Option<u64> {
    if data.len() != 1 + 8 || data.first() != Some(&message_id::ID_CONNECTED_PING) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    bs.read_u64()
}

/// 源 `RakPeer.cpp:5563-5567` 的 `ID_CONNECTED_PONG`：`id + sendPingTime(u64) + now(u64)`。
pub fn build_connected_pong(send_ping_time: u64, now_ms: u64) -> Vec<u8> {
    let mut bs = BitStream::new();
    bs.write_u8(message_id::ID_CONNECTED_PONG);
    bs.write_u64(send_ping_time);
    bs.write_u64(now_ms);
    bs.data().to_vec()
}

/// 源 `RakPeer.cpp:5539-5552`：要求 `byteSize == 1 + 2*Time`，返回
/// `(sendPingTime, sendPongTime)`。
pub fn parse_connected_pong(data: &[u8]) -> Option<(u64, u64)> {
    if data.len() != 1 + 8 + 8 || data.first() != Some(&message_id::ID_CONNECTED_PONG) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    let send_ping_time = bs.read_u64()?;
    let send_pong_time = bs.read_u64()?;
    Some((send_ping_time, send_pong_time))
}

/// 源 `ParseConnectionRequestPacket` 的密码不匹配应答（RakPeer.cpp:3174-3177）：
/// `ID_INVALID_PASSWORD + myGuid(u64)`（连接态消息，无 OFFLINE_ID）。
pub fn build_invalid_password(server_guid: u64) -> Vec<u8> {
    let mut bs = BitStream::new();
    bs.write_u8(message_id::ID_INVALID_PASSWORD);
    bs.write_u64(server_guid);
    bs.data().to_vec()
}

/// 解析 `ID_INVALID_PASSWORD`（`id + guid`）。
pub fn parse_invalid_password(data: &[u8]) -> Option<u64> {
    if data.len() != 1 + 8 || data.first() != Some(&message_id::ID_INVALID_PASSWORD) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    bs.read_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(ip: u32, port: u16) -> SystemAddress {
        SystemAddress {
            binary_address: ip,
            port,
        }
    }

    fn zero_internals() -> [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS] {
        [SystemAddress::default(); MAXIMUM_NUMBER_OF_INTERNAL_IDS]
    }

    #[test]
    fn connection_request_roundtrip() {
        let bytes = build_connection_request(0x1122_3344_5566_7788, 0x0102_0304_0506_0708, b"pw");
        let req = parse_connection_request(&bytes).expect("parse");
        assert_eq!(req.guid, 0x1122_3344_5566_7788);
        assert_eq!(req.incoming_timestamp, 0x0102_0304_0506_0708);
        assert!(!req.do_security);
        assert_eq!(req.password, b"pw".to_vec());
        assert!(connection_request_password_ok(&req, b"pw"));
        assert!(!connection_request_password_ok(&req, b"px"));
        assert!(connection_request_password_ok(
            &parse_connection_request(&build_connection_request(1, 2, b"")).expect("empty pw"),
            b""
        ));
        // 长度（1+8+8+1+2）
        assert_eq!(bytes.len(), 20);
        assert_eq!(bytes[0], message_id::ID_CONNECTION_REQUEST);
        // 非该 id / 过短 → None
        assert!(parse_connection_request(&[9]).is_none());
        assert!(parse_connection_request(&bytes[1..]).is_none());
    }

    #[test]
    fn connection_request_accepted_roundtrip() {
        let mut internals = zero_internals();
        internals[0] = addr(0x0100_007F, 19132);
        internals[9] = addr(0x0A00_0001, 5555);
        let bytes = build_connection_request_accepted(
            addr(0x0A00_0001, 5555),
            3,
            &internals,
            0xAABB,
            0xCCDD,
        );
        let parsed = parse_connection_request_accepted(&bytes).expect("parse");
        assert_eq!(parsed.external_address, addr(0x0A00_0001, 5555));
        assert_eq!(parsed.system_index, 3);
        assert_eq!(parsed.internal_ids[0], internals[0]);
        assert_eq!(parsed.internal_ids[1], SystemAddress::default());
        assert_eq!(parsed.internal_ids[9], internals[9]);
        assert_eq!(parsed.send_ping_time, 0xAABB);
        assert_eq!(parsed.send_pong_time, 0xCCDD);
        // 1 + 7 + 2 + 10*7 + 8 + 8 = 96
        assert_eq!(bytes.len(), 96);
        assert_eq!(bytes[0], message_id::ID_CONNECTION_REQUEST_ACCEPTED);
    }

    #[test]
    fn new_incoming_connection_roundtrip() {
        let mut internals = zero_internals();
        internals[0] = addr(0x0100_007F, 19132);
        let bytes = build_new_incoming_connection(addr(0x0A00_0001, 5555), &internals, 0x10, 0x20);
        let parsed = parse_new_incoming_connection(&bytes).expect("parse");
        assert_eq!(parsed.address, addr(0x0A00_0001, 5555));
        assert_eq!(parsed.internal_ids[0], internals[0]);
        assert_eq!(parsed.send_ping_time, 0x10);
        assert_eq!(parsed.send_pong_time, 0x20);
        assert_eq!(bytes.len(), 1 + 7 + 10 * 7 + 8 + 8);
        assert_eq!(bytes[0], message_id::ID_NEW_INCOMING_CONNECTION);
    }

    #[test]
    fn disconnection_and_ping_pong_and_invalid_password() {
        assert_eq!(
            build_disconnection_notification(),
            vec![message_id::ID_DISCONNECTION_NOTIFICATION]
        );

        let ping = build_connected_ping(0x1234);
        assert_eq!(ping.len(), 9);
        assert_eq!(parse_connected_ping(&ping), Some(0x1234));
        assert_eq!(parse_connected_ping(&ping[..8]), None);

        let pong = build_connected_pong(0x1234, 0x5678);
        assert_eq!(pong.len(), 17);
        assert_eq!(parse_connected_pong(&pong), Some((0x1234, 0x5678)));
        assert_eq!(parse_connected_pong(&pong[..16]), None);

        let bad = build_invalid_password(0xFEED);
        assert_eq!(bad.len(), 9);
        assert_eq!(parse_invalid_password(&bad), Some(0xFEED));
        assert_eq!(parse_invalid_password(&bad[..8]), None);
    }
}
