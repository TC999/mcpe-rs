//! 源 `raknet/RakPeer.cpp` 的 `ID_CONNECTION_REQUEST` 处理（PORT-NET-036，L0 golden）：
//!
//! - `ParseConnectionRequestPacket`（:3095-3186，`LIBCAT_SECURITY==0` 路径）；
//! - `OnConnectionRequest`（:3188-3202）。
//!
//! 常量：`MAXIMUM_NUMBER_OF_INTERNAL_IDS = 10`（RakNetDefines.h:66）；
//! `bs.Read(guid)` 为 `Read<uint64_t>`（大端，BitStream.h:1537-1541）；`BitStream::Write(系统地址)` 见
//! `offline_handshake::write_system_address`。

use crate::bitstream::BitStream;
use crate::raknet::connection_state::ConnectMode;
use crate::raknet::offline_handshake::write_system_address;
use crate::raknet_instance::message_id;
use crate::raknet_instance::SystemAddress;

/// 源 `MAXIMUM_NUMBER_OF_INTERNAL_IDS`（RakNetDefines.h:66）。
pub const MAXIMUM_NUMBER_OF_INTERNAL_IDS: usize = 10;

/// 连接请求处理结果（源两个出口）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionRequestResult {
    /// `bs.Read(incomingTimestamp)` 的值（`OnConnectionRequest` 回写）。
    pub incoming_timestamp: u64,
    /// 是否密码错误（源 `incomingPasswordLength != passwordLength || memcmp != 0`）。
    pub invalid_password: bool,
    /// 新的 `remoteSystem->connectMode`：
    /// 密码错 → `DISCONNECT_ASAP_SILENTLY(2)`；否则 `HANDLING_CONNECTION_REQUEST(5)`。
    pub new_connect_mode: ConnectMode,
    /// 发送的报文：`ID_INVALID_PASSWORD + my_guid` 或 `ID_CONNECTION_REQUEST_ACCEPTED` 载荷。
    pub reply: Vec<u8>,
}

/// 源 `OnConnectionRequest(remoteSystem, incomingTimestamp)`（:3188-3202）：
///
/// `ID_CONNECTION_REQUEST_ACCEPTED` + `systemAddress`（6 字节）+ `systemIndex`（u16 BE）+
/// `ipList[0..10]`（各 6 字节）+ `incomingTimestamp`（u64 BE）+ `RakNet::GetTime()`（u64 BE）。
pub fn on_connection_request(
    system_address: SystemAddress,
    system_index: u16,
    ip_list: &[SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    incoming_timestamp: u64,
    now: u64,
) -> Vec<u8> {
    let mut bs = BitStream::new();
    bs.write_u8(message_id::ID_CONNECTION_REQUEST_ACCEPTED);
    write_system_address(&mut bs, system_address);
    bs.write_u16(system_index);
    for addr in ip_list {
        write_system_address(&mut bs, *addr);
    }
    bs.write_u64(incoming_timestamp);
    bs.write_u64(now);
    bs.data().to_vec()
}

/// 源 `ParseConnectionRequestPacket(remoteSystem, systemAddress, data, byteSize)`（:3095-3186，无安全层）：
///
/// 读 id(1) + guid(8 BE) + incomingTimestamp(8 BE) + doSecurity(1 字节，安全层关闭时忽略)；
/// password = 剩余字节；`incoming_password.len() != password.len()` 或内容不等 →
/// 回 `ID_INVALID_PASSWORD + my_guid`、`connectMode = DISCONNECT_ASAP_SILENTLY`；
/// 否则 `connectMode = HANDLING_CONNECTION_REQUEST` 并调用 `OnConnectionRequest`。
/// 数据不足 → None（源 BitStream 读取失败时后续行为未定义/依赖默认值）。
pub fn parse_connection_request_packet(
    data: &[u8],
    incoming_password: &[u8],
    my_guid: u64,
    system_address: SystemAddress,
    system_index: u16,
    ip_list: &[SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    now: u64,
) -> Option<ConnectionRequestResult> {
    let mut bs = BitStream::from_data(data);
    bs.read_u8()?; // IgnoreBytes(sizeof(MessageID))
    let _guid = bs.read_u64()?; // Read(guid) → Read(uint64_t)（大端）
    let incoming_timestamp = bs.read_u64()?;
    let _do_security = bs.read_u8()?;
    let read_bytes = bs.read_offset() >> 3; // BITS_TO_BYTES(bs.GetReadOffset())
    let password = data.get(read_bytes..)?;
    let invalid_password =
        incoming_password.len() != password.len() || incoming_password != password;
    if invalid_password {
        let mut reply = BitStream::new();
        reply.write_u8(message_id::ID_INVALID_PASSWORD);
        reply.write_u64(my_guid);
        Some(ConnectionRequestResult {
            incoming_timestamp,
            invalid_password: true,
            new_connect_mode: ConnectMode::DisconnectAsapSilently,
            reply: reply.data().to_vec(),
        })
    } else {
        Some(ConnectionRequestResult {
            incoming_timestamp,
            invalid_password: false,
            new_connect_mode: ConnectMode::HandlingConnectionRequest,
            reply: on_connection_request(
                system_address,
                system_index,
                ip_list,
                incoming_timestamp,
                now,
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unassigned_list() -> [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS] {
        [SystemAddress {
            binary_address: 0,
            port: 0,
        }; MAXIMUM_NUMBER_OF_INTERNAL_IDS]
    }

    fn request_data(guid: u64, timestamp: u64, password: &[u8]) -> Vec<u8> {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_CONNECTION_REQUEST);
        bs.write_u64(guid);
        bs.write_u64(timestamp);
        bs.write_u8(0); // doSecurity
        bs.write_aligned_bytes(password);
        bs.data().to_vec()
    }

    #[test]
    fn accepted_with_empty_password_and_reply_layout() {
        let data = request_data(2748, 12345, &[]);
        let sys = SystemAddress {
            binary_address: 100,
            port: 5000,
        };
        let r = parse_connection_request_packet(&data, &[], 777, sys, 1, &unassigned_list(), 9000)
            .expect("parse");
        assert!(!r.invalid_password);
        assert_eq!(r.incoming_timestamp, 12345);
        assert_eq!(r.new_connect_mode, ConnectMode::HandlingConnectionRequest);
        assert_eq!(r.reply[0], message_id::ID_CONNECTION_REQUEST_ACCEPTED);
        // 长度 = 1 + 7(sysaddr) + 2 + 10*7(ipList) + 8 + 8 = 96
        assert_eq!(r.reply.len(), 96);
        let mut bs = BitStream::from_data(&r.reply[1..]);
        let a = crate::raknet::offline_handshake::read_system_address(&mut bs).expect("sysaddr");
        assert_eq!(a, sys);
        assert_eq!(bs.read_u16(), Some(1));
        let mut zeros = 0;
        for _ in 0..MAXIMUM_NUMBER_OF_INTERNAL_IDS {
            let ip = crate::raknet::offline_handshake::read_system_address(&mut bs).expect("ip");
            assert_eq!(
                ip,
                SystemAddress {
                    binary_address: 0,
                    port: 0
                }
            );
            zeros += 1;
        }
        assert_eq!(zeros, 10);
        assert_eq!(bs.read_u64(), Some(12345));
        assert_eq!(bs.read_u64(), Some(9000));
    }

    #[test]
    fn password_mismatch_and_match() {
        let data = request_data(2748, 12345, b"secret");
        let sys = SystemAddress {
            binary_address: 100,
            port: 5000,
        };
        // 长度不符 → invalid
        let r =
            parse_connection_request_packet(&data, b"secre", 777, sys, 1, &unassigned_list(), 9000)
                .unwrap();
        assert!(r.invalid_password);
        assert_eq!(r.new_connect_mode, ConnectMode::DisconnectAsapSilently);
        assert_eq!(r.reply, vec![24, 0, 0, 0, 0, 0, 0, 3, 9]);
        // 内容不符 → invalid（同长度）
        let r = parse_connection_request_packet(
            &data,
            b"secrex",
            777,
            sys,
            1,
            &unassigned_list(),
            9000,
        )
        .unwrap();
        assert!(r.invalid_password);
        // 匹配 → accepted
        let r = parse_connection_request_packet(
            &data,
            b"secret",
            777,
            sys,
            1,
            &unassigned_list(),
            9000,
        )
        .unwrap();
        assert!(!r.invalid_password);
        assert_eq!(r.new_connect_mode, ConnectMode::HandlingConnectionRequest);
        // 数据不足 → None
        assert!(parse_connection_request_packet(
            &[9, 0, 0],
            b"",
            777,
            sys,
            1,
            &unassigned_list(),
            9000
        )
        .is_none());
    }
}
