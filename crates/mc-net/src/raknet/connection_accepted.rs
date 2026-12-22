//! 源 `raknet/RakPeer.cpp` `ProcessNetworkPacket` 的 `ID_CONNECTION_REQUEST_ACCEPTED` 分支
//! （:5606-5699，客户端侧，L0 golden；PORT-NET-037）。
//!
//! 覆盖：允许/已连接判定、字段解析（外部 ID、systemIndex、theirInternalSystemAddress[10]、
//! sendPingTime/sendPongTime）、`OnConnectedPong`（:4008-4032）、`ID_NEW_INCOMING_CONNECTION` 应答
//! （:5666-5673）、`PingInternal`（:3728-3741）。

use crate::bitstream::BitStream;
use crate::raknet::connection_state::ConnectMode;
use crate::raknet::offline_handshake::{read_system_address, write_system_address};
use crate::raknet_instance::message_id;
use crate::raknet_instance::SystemAddress;

/// 源 `MAXIMUM_NUMBER_OF_INTERNAL_IDS`（RakNetDefines.h:66）。
pub const MAXIMUM_NUMBER_OF_INTERNAL_IDS: usize = 10;
/// 源 `PING_TIMES_ARRAY_SIZE`（RakNetTypes.h:437）。
pub const PING_TIMES_ARRAY_SIZE: usize = 5;

/// 源 `PingAndClockDifferential`（RakPeer.h:606-610）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PingAndClockDifferential {
    /// `unsigned short pingTime`。
    pub ping_time: u16,
    /// `RakNet::Time clockDifferential`（u64）。
    pub clock_differential: u64,
}

/// 源 `RemoteSystemStruct` 的 ping 记录字段（`pingAndClockDifferential[]`、
/// `pingAndClockDifferentialWriteIndex`、`lowestPing`；初始化值见 `AssignSystemAddressToRemoteSystemList`:
/// 数组项 `pingTime=65535, clockDifferential=0`、`writeIndex=0`、`lowestPing=65535`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingTracker {
    pub entries: [PingAndClockDifferential; PING_TIMES_ARRAY_SIZE],
    pub write_index: usize,
    pub lowest_ping: u16,
}

impl Default for PingTracker {
    fn default() -> Self {
        let mut entries = [PingAndClockDifferential::default(); PING_TIMES_ARRAY_SIZE];
        for e in entries.iter_mut() {
            e.ping_time = 65535;
            e.clock_differential = 0;
        }
        PingTracker {
            entries,
            write_index: 0,
            lowest_ping: 65535,
        }
    }
}

impl PingTracker {
    /// 源 `OnConnectedPong(sendPingTime, sendPongTime, remoteSystem)`（:4008-4032）：
    /// `time = RakNet::GetTime()`；`ping = time > sendPingTime ? time - sendPingTime : 0`；
    /// `pingTime = (unsigned short) ping`；
    /// `clockDifferential = sendPongTime - (time/2 + sendPingTime/2)`；
    /// `lowestPing == 0xFFFF || lowestPing > (int) ping` → `lowestPing = (unsigned short) ping`；
    /// `writeIndex = (writeIndex + 1) % 5`。
    pub fn on_connected_pong(&mut self, send_ping_time: u64, send_pong_time: u64, now: u64) {
        let ping = now.saturating_sub(send_ping_time);
        let slot = self.write_index;
        self.entries[slot].ping_time = ping as u16;
        self.entries[slot].clock_differential =
            send_pong_time.wrapping_sub(now / 2 + send_ping_time / 2);
        let ping_i32 = ping as i32; // 源 (int) ping：截断为 32 位有符号
        if self.lowest_ping == 0xFFFF || (self.lowest_ping as i32) > ping_i32 {
            self.lowest_ping = ping as u16;
        }
        self.write_index += 1;
        if self.write_index == PING_TIMES_ARRAY_SIZE {
            self.write_index = 0;
        }
    }
}

/// 源 `ID_CONNECTION_REQUEST_ACCEPTED` 分支结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionAcceptedResult {
    /// `allowConnection`（`mode ∈ {HANDLING_CONNECTION_REQUEST, REQUESTED_CONNECTION} || migration`）。
    pub allowed: bool,
    /// 源 `alreadyConnected`（`mode == HANDLING_CONNECTION_REQUEST`）。
    pub already_connected: bool,
    /// 新 connectMode（仅 allow 时 `Some(Connected)`）。
    pub new_connect_mode: Option<ConnectMode>,
    /// `inBitStream.Read(externalID)`。
    pub external_id: SystemAddress,
    /// `inBitStream.Read(systemIndex)`（u16）。
    pub system_index: u16,
    /// `theirInternalSystemAddress[10]`。
    pub their_internal_system_address: [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    pub send_ping_time: u64,
    pub send_pong_time: u64,
    /// 源 `AllocPacket(byteSize, data)`（原样数据；仅 allow 时产生）。
    pub producer_packet: Vec<u8>,
    /// 源 `outBitStream`：`ID_NEW_INCOMING_CONNECTION + systemAddress + ipList[10] + sendPongTime + now`。
    pub new_incoming_connection: Vec<u8>,
    /// 源 `!alreadyConnected` 时 `PingInternal(...)`：`ID_CONNECTED_PING + now`。
    pub ping_packet: Option<Vec<u8>>,
}

/// 源 `ProcessNetworkPacket` 的 `ID_CONNECTION_REQUEST_ACCEPTED` 分支（:5606-5699，`LIBCAT_SECURITY==0`）。
///
/// 长度条件：`byteSize > 1+4+2+2+16 (=25)`（严格大于）；不足 → `None`（源 `RakAssert(0)` 并丢包）。
/// `allowConnection = mode==HANDLING_CONNECTION_REQUEST || mode==REQUESTED_CONNECTION ||
/// allowConnectionResponseIPMigration`；`alreadyConnected = mode==HANDLING_CONNECTION_REQUEST`；
/// `!allowConnection` → `allowed=false`（源忽略并 free，无投递/无发送）。
/// 允许时：解析并 `OnConnectedPong(sendPingTime, sendPongTime, now, ping_tracker)`，
/// `new_connect_mode=Some(Connected)`，构造 producer 包、`ID_NEW_INCOMING_CONNECTION` 应答（写入 sender
/// `system_address`（源 systemAddress 参数）+ `ip_list[10]` + `sendPongTime` + `now`），
/// 非 alreadyConnected 时构造 `PingInternal` 报文。
pub fn handle_connection_request_accepted(
    data: &[u8],
    connect_mode: ConnectMode,
    allow_connection_response_ip_migration: bool,
    system_address: SystemAddress,
    ip_list: &[SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    now: u64,
    ping_tracker: &mut PingTracker,
) -> Option<ConnectionAcceptedResult> {
    if data.len() <= 1 + 4 + 2 + 2 + 8 + 8 {
        return None;
    }
    let allow_connection = connect_mode == ConnectMode::HandlingConnectionRequest
        || connect_mode == ConnectMode::RequestedConnection
        || allow_connection_response_ip_migration;
    let already_connected = connect_mode == ConnectMode::HandlingConnectionRequest;
    if !allow_connection {
        return Some(ConnectionAcceptedResult {
            allowed: false,
            already_connected,
            new_connect_mode: None,
            external_id: SystemAddress {
                binary_address: 0,
                port: 0,
            },
            system_index: 0,
            their_internal_system_address: [SystemAddress {
                binary_address: 0,
                port: 0,
            }; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
            send_ping_time: 0,
            send_pong_time: 0,
            producer_packet: Vec::new(),
            new_incoming_connection: Vec::new(),
            ping_packet: None,
        });
    }

    let mut bs = BitStream::from_data(data);
    bs.read_u8()?; // IgnoreBits(8)
    let external_id = read_system_address(&mut bs)?;
    let system_index = bs.read_u16()?;
    let mut their_internal = [SystemAddress {
        binary_address: 0,
        port: 0,
    }; MAXIMUM_NUMBER_OF_INTERNAL_IDS];
    for slot in their_internal.iter_mut() {
        *slot = read_system_address(&mut bs)?;
    }
    let send_ping_time = bs.read_u64()?;
    let send_pong_time = bs.read_u64()?;

    ping_tracker.on_connected_pong(send_ping_time, send_pong_time, now);

    let mut out = BitStream::new();
    out.write_u8(message_id::ID_NEW_INCOMING_CONNECTION);
    write_system_address(&mut out, system_address);
    for addr in ip_list {
        write_system_address(&mut out, *addr);
    }
    out.write_u64(send_pong_time);
    out.write_u64(now);

    let ping_packet = if !already_connected {
        let mut ping = BitStream::new();
        ping.write_u8(message_id::ID_CONNECTED_PING);
        ping.write_u64(now);
        Some(ping.data().to_vec())
    } else {
        None
    };

    Some(ConnectionAcceptedResult {
        allowed: true,
        already_connected,
        new_connect_mode: Some(ConnectMode::Connected),
        external_id,
        system_index,
        their_internal_system_address: their_internal,
        send_ping_time,
        send_pong_time,
        producer_packet: data.to_vec(),
        new_incoming_connection: out.data().to_vec(),
        ping_packet,
    })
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

    fn accepted_data(ext_ip: u32, ext_port: u16, sys_index: u16, ping: u64, pong: u64) -> Vec<u8> {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_CONNECTION_REQUEST_ACCEPTED);
        write_system_address(
            &mut bs,
            SystemAddress {
                binary_address: ext_ip,
                port: ext_port,
            },
        );
        bs.write_u16(sys_index);
        for _ in 0..MAXIMUM_NUMBER_OF_INTERNAL_IDS {
            write_system_address(
                &mut bs,
                SystemAddress {
                    binary_address: 0,
                    port: 0,
                },
            );
        }
        bs.write_u64(ping);
        bs.write_u64(pong);
        bs.data().to_vec()
    }

    #[test]
    fn requested_connection_accepts_and_builds_replies() {
        let data = accepted_data(9, 9, 2, 1000, 2000);
        let mut tracker = PingTracker::default();
        let r = handle_connection_request_accepted(
            &data,
            ConnectMode::RequestedConnection,
            false,
            SystemAddress {
                binary_address: 100,
                port: 5000,
            },
            &unassigned_list(),
            1500,
            &mut tracker,
        )
        .expect("result");
        assert!(r.allowed);
        assert!(!r.already_connected);
        assert_eq!(r.new_connect_mode, Some(ConnectMode::Connected));
        assert_eq!(
            r.external_id,
            SystemAddress {
                binary_address: 9,
                port: 9
            }
        );
        assert_eq!(r.system_index, 2);
        assert_eq!(r.send_ping_time, 1000);
        assert_eq!(r.send_pong_time, 2000);
        assert_eq!(r.producer_packet, data);
        // ping: 1500 - 1000 = 500
        assert_eq!(tracker.entries[0].ping_time, 500);
        assert_eq!(
            tracker.entries[0].clock_differential,
            2000u64.wrapping_sub(1500 / 2 + 1000 / 2)
        );
        assert_eq!(tracker.lowest_ping, 500);
        assert_eq!(tracker.write_index, 1);
        // new incoming: 1 + 7 + 10*7 + 8 + 8 = 94
        assert_eq!(r.new_incoming_connection.len(), 94);
        assert_eq!(
            r.new_incoming_connection[0],
            message_id::ID_NEW_INCOMING_CONNECTION
        );
        // ping packet present & not already connected
        let ping = r.ping_packet.expect("ping");
        assert_eq!(ping.len(), 9);
        assert_eq!(ping[0], message_id::ID_CONNECTED_PING);
    }

    #[test]
    fn handling_mode_sets_already_connected_and_no_ping() {
        let data = accepted_data(9, 9, 2, 1000, 2000);
        let mut tracker = PingTracker::default();
        let r = handle_connection_request_accepted(
            &data,
            ConnectMode::HandlingConnectionRequest,
            false,
            SystemAddress {
                binary_address: 100,
                port: 5000,
            },
            &unassigned_list(),
            1500,
            &mut tracker,
        )
        .expect("result");
        assert!(r.allowed);
        assert!(r.already_connected);
        assert!(r.ping_packet.is_none());
    }

    #[test]
    fn disallowed_and_too_short() {
        let data = accepted_data(9, 9, 2, 1000, 2000);
        let mut tracker = PingTracker::default();
        // CONNECTED 且无 migration → 不允许
        let r = handle_connection_request_accepted(
            &data,
            ConnectMode::Connected,
            false,
            SystemAddress {
                binary_address: 100,
                port: 5000,
            },
            &unassigned_list(),
            1500,
            &mut tracker,
        )
        .expect("result");
        assert!(!r.allowed);
        assert!(r.new_incoming_connection.is_empty());
        assert!(r.producer_packet.is_empty());
        assert!(r.ping_packet.is_none());
        assert_eq!(r.new_connect_mode, None);
        // migration=true → 允许
        let r = handle_connection_request_accepted(
            &data,
            ConnectMode::Connected,
            true,
            SystemAddress {
                binary_address: 100,
                port: 5000,
            },
            &unassigned_list(),
            1500,
            &mut tracker,
        )
        .unwrap();
        assert!(r.allowed);
        // 长度 <= 25 → None
        let mut short = accepted_data(9, 9, 2, 1000, 2000);
        short.truncate(25);
        assert!(handle_connection_request_accepted(
            &short,
            ConnectMode::RequestedConnection,
            false,
            SystemAddress {
                binary_address: 100,
                port: 5000
            },
            &unassigned_list(),
            1500,
            &mut tracker,
        )
        .is_none());
    }
}
