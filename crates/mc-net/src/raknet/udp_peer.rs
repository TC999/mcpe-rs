//! 阶段 3 接线：基于 `UdpTransport` + 已移植 RakNet 协议模块的最小真实 `RakPeer`（PORT-NET-039）。
//!
//! 覆盖（均为已验证的 L0 golden 模块的组合）：
//! - 离线消息：`is_offline_message` / `unconnected_ping_response` / `unconnected_pong_delivery` /
//!   `out_of_band_delivery` / `BanList` 封禁查询（`ID_CONNECTION_BANNED` 回应）；
//! - 握手：`handle_open_connection_request_1`、`resolve_request_2` + 槽位分配、
//!   `parse_reply_1` → `build_request_2`、`parse_reply_2` → `ID_CONNECTION_REQUEST`、
//!   `parse_connection_request_packet`（服务端）、`handle_connection_request_accepted`（客户端）；
//! - 连接尝试重试：`RequestedConnectionQueue::run_update_cycle`（发送 `REQUEST_1`）；
//! - `Ping`（离线 ping 报文）与 `PingInternal`（`ID_CONNECTED_PING`）。
//!
//! 未覆盖（后续卡）：可靠性层（`ReliabilityLayer`）的 datagram 编解码与用户数据收发（`send` 暂返回 false），
//! 安全层（本构建关闭），多 socket/线程，ping 统计维护等。

use std::collections::VecDeque;
use std::net::Ipv4Addr;

use crate::bitstream::BitStream;
use crate::raknet::ban_list::BanList;
use crate::raknet::connection_accepted::{
    handle_connection_request_accepted, PingTracker, MAXIMUM_NUMBER_OF_INTERNAL_IDS,
};
use crate::raknet::connection_request::parse_connection_request_packet;
use crate::raknet::connection_state::{
    ConnectMode, PeerAddress, PeerConnectionState, PeerGuid, SYSTEM_INDEX_NONE,
};
use crate::raknet::offline::{
    is_offline_message, out_of_band_delivery, unconnected_ping_response, unconnected_pong_delivery,
    OFFLINE_MESSAGE_DATA_ID,
};
use crate::raknet::offline_handshake::{
    build_request_2, handle_open_connection_request_1, parse_reply_1, parse_reply_2,
    parse_request_2, resolve_request_2,
};
use crate::raknet::requested_connection::{
    RequestedConnectionAttempt, RequestedConnectionQueue, RetryAction,
};
use crate::raknet_instance::message_id;
use crate::raknet_instance::{
    PacketPriority, PacketReliability, PeerEvent, RakPeer, SendTarget, SystemAddress,
};
use crate::udp_transport::UdpTransport;

/// 源 `RakPeer` 的最小真实实现（UDP）。
pub struct UdpRakPeer {
    transport: Option<UdpTransport>,
    active: bool,
    guid: u64,
    maximum_incoming_connections: u16,
    offline_ping_response: Vec<u8>,
    error_state: i32,
    /// 源 `remoteSystemList`（`maximumNumberOfPeers` = `remote_systems.len()`）。
    pub peer: PeerConnectionState,
    /// 源 `requestedConnectionQueue`。
    pub requested: RequestedConnectionQueue,
    /// 源 `banList`。
    pub ban_list: BanList,
    /// 源 `pingAndClockDifferential` 等（本卡单连接模型）。
    pub pings: PingTracker,
    producer: VecDeque<PeerEvent>,
    local_ip_list: [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    now_ms: u32,
}

impl UdpRakPeer {
    /// `guid` 为源 `myGuid`（由调用方生成/注入）。
    pub fn new(guid: u64) -> Self {
        UdpRakPeer {
            transport: None,
            active: false,
            guid,
            maximum_incoming_connections: 0,
            offline_ping_response: Vec::new(),
            error_state: 0,
            peer: PeerConnectionState::new(0),
            requested: RequestedConnectionQueue::new(),
            ban_list: BanList::new(),
            pings: PingTracker::default(),
            producer: VecDeque::new(),
            local_ip_list: [SystemAddress {
                binary_address: 0,
                port: 0,
            }; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
            now_ms: 0,
        }
    }

    /// 本地绑定端口（`startup` 后可用）。源 `GetInternalID`/`socketList[0]` 的端口。
    pub fn local_port(&self) -> Option<u16> {
        self.transport.as_ref().and_then(|t| t.local_port().ok())
    }

    /// 驱动一次：泵收件箱（非阻塞）、驱动连接尝试重试队列。调用方周期性调用（源 `RunUpdateCycle` 的部分）。
    pub fn update(&mut self, now_ms: u32) {
        self.now_ms = now_ms;
        let mut buf = [0u8; 4096];
        let mut inbound: Vec<(Vec<u8>, SystemAddress)> = Vec::new();
        if let Some(t) = &self.transport {
            while let Ok(Some((len, sender))) = t.recv_from(&mut buf) {
                inbound.push((buf[..len].to_vec(), sender));
            }
        }
        for (data, sender) in inbound {
            self.handle_datagram(&data, sender, now_ms);
        }

        // 驱动 requestedConnectionQueue（REQUEST_1 重试：RunUpdateCycle :5166-5315）
        let actions = self.requested.run_update_cycle(now_ms);
        for action in actions {
            match action {
                RetryAction::SendAttempt { to, packet } => {
                    let sa = SystemAddress {
                        binary_address: to.binary_address,
                        port: to.port,
                    };
                    self.send_raw(&packet, sa);
                }
                RetryAction::Removed { failed_notify } => {
                    if failed_notify {
                        self.producer.push_back(PeerEvent {
                            data: vec![message_id::ID_CONNECTION_ATTEMPT_FAILED],
                            guid: 0,
                            system_address: SystemAddress {
                                binary_address: 0,
                                port: 0,
                            },
                        });
                    }
                }
            }
        }
    }

    fn send_raw(&self, data: &[u8], target: SystemAddress) {
        if let Some(t) = &self.transport {
            let _ = t.send_to(data, target);
        }
    }

    /// 源 `AllowIncomingConnections`（:3723-3725）：`GetNumberOfRemoteInitiatedConnections() < GetMaximumIncomingConnections()`。
    fn allow_incoming_connections(&self) -> bool {
        let connected = self
            .peer
            .remote_systems
            .iter()
            .filter(|rs| rs.is_active && rs.connect_mode == ConnectMode::Connected)
            .count() as u16;
        connected < self.maximum_incoming_connections
    }

    fn handle_datagram(&mut self, data: &[u8], sender: SystemAddress, now_ms: u32) {
        let Some(&first) = data.first() else {
            return;
        };
        // 封禁检查（ProcessOfflineNetworkPacket :4157-4175）
        let ip_string = Ipv4Addr::from(sender.binary_address.to_le_bytes()).to_string();
        if self.ban_list.is_banned(&ip_string, now_ms) {
            let mut bs = BitStream::new();
            bs.write_u8(message_id::ID_CONNECTION_BANNED);
            bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
            bs.write_u64(self.guid);
            self.send_raw(bs.data(), sender);
            return;
        }
        if !is_offline_message(data) {
            // 已连接数据报（可靠性层）尚未接入（后续卡）
            return;
        }
        if first == message_id::ID_UNCONNECTED_PING
            || first == message_id::ID_UNCONNECTED_PING_OPEN_CONNECTIONS
        {
            if let Some(resp) = unconnected_ping_response(
                data,
                self.guid,
                &self.offline_ping_response,
                self.allow_incoming_connections(),
            ) {
                self.send_raw(&resp.pong, sender);
                self.producer.push_back(PeerEvent {
                    data: vec![resp.delivered_id],
                    guid: 0,
                    system_address: sender,
                });
            }
        } else if first == message_id::ID_UNCONNECTED_PONG {
            if let Some(d) = unconnected_pong_delivery(data) {
                self.producer.push_back(PeerEvent {
                    data: d.data,
                    guid: d.guid,
                    system_address: sender,
                });
            }
        } else if first == message_id::ID_OUT_OF_BAND_INTERNAL {
            if let Some(d) = out_of_band_delivery(data) {
                self.producer.push_back(PeerEvent {
                    data: d.data,
                    guid: d.guid,
                    system_address: sender,
                });
            }
        } else if first == message_id::ID_OPEN_CONNECTION_REQUEST_1 {
            if let Some(reply) = handle_open_connection_request_1(data, self.guid) {
                self.send_raw(&reply, sender);
            }
        } else if first == message_id::ID_OPEN_CONNECTION_REQUEST_2 {
            self.handle_request_2(data, sender, now_ms);
        } else if first == message_id::ID_OPEN_CONNECTION_REPLY_1 {
            if let Some(reply1) = parse_reply_1(data) {
                let req2 = build_request_2(&reply1, sender, self.guid);
                self.send_raw(&req2, sender);
            }
        } else if first == message_id::ID_OPEN_CONNECTION_REPLY_2 {
            self.handle_reply_2(data, sender, now_ms);
        } else if first == message_id::ID_CONNECTION_REQUEST {
            self.handle_connection_request(data, sender, now_ms);
        } else if first == message_id::ID_CONNECTION_REQUEST_ACCEPTED {
            self.handle_connection_accepted(data, sender, now_ms);
        } else if first == message_id::ID_NEW_INCOMING_CONNECTION {
            self.handle_new_incoming_connection(data, sender);
        } else if matches!(
            first,
            message_id::ID_CONNECTION_ATTEMPT_FAILED
                | message_id::ID_NO_FREE_INCOMING_CONNECTIONS
                | message_id::ID_CONNECTION_BANNED
                | message_id::ID_ALREADY_CONNECTED
                | message_id::ID_INVALID_PASSWORD
                | message_id::ID_IP_RECENTLY_CONNECTED
                | message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION
        ) {
            // 失败类单字节包（源 :4659-4710 的投递部分是 data[0] + guid：简化只投递 id）
            self.producer.push_back(PeerEvent {
                data: vec![first],
                guid: 0,
                system_address: sender,
            });
        }
    }

    fn handle_request_2(&mut self, data: &[u8], sender: SystemAddress, now_ms: u32) {
        let allow_incoming = self.allow_incoming_connections();
        let Some(resolution) = resolve_request_2(data, &self.peer, sender, allow_incoming, false)
        else {
            return;
        };
        if resolution.outcome == 0 && allow_incoming {
            if let Some(request) = parse_request_2(data) {
                let addr = PeerAddress::new(sender.binary_address, sender.port, SYSTEM_INDEX_NONE);
                let r = self.peer.assign_system_address_to_remote_system_list(
                    addr,
                    ConnectMode::UnverifiedSender,
                    PeerGuid::new(request.guid, SYSTEM_INDEX_NONE),
                    request.mtu as i32,
                    false,
                    false,
                    now_ms,
                );
                if r.this_ip_connected_recently {
                    let mut bs = BitStream::new();
                    bs.write_u8(message_id::ID_IP_RECENTLY_CONNECTED);
                    bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
                    bs.write_u64(request.guid);
                    self.send_raw(bs.data(), sender);
                    return;
                }
            }
        }
        self.send_raw(&resolution.reply, sender);
    }

    fn handle_reply_2(&mut self, data: &[u8], sender: SystemAddress, now_ms: u32) {
        let Some(reply2) = parse_reply_2(data) else {
            return;
        };
        let addr = PeerAddress::new(sender.binary_address, sender.port, SYSTEM_INDEX_NONE);
        // 源在收到 REPLY_2 后把 RequestedConnectionStruct 从队列移交给 remoteSystem（简化：移除尝试项）
        if let Some(pos) = self.requested.attempts.iter().position(|a| {
            a.system_address.binary_address == sender.binary_address
                && a.system_address.port == sender.port
        }) {
            self.requested.attempts.remove(pos);
        }
        if self
            .peer
            .get_remote_system_from_system_address(addr, true, true)
            .is_none()
        {
            self.peer.assign_system_address_to_remote_system_list(
                addr,
                ConnectMode::RequestedConnection,
                PeerGuid::new(reply2.guid, SYSTEM_INDEX_NONE),
                reply2.mtu as i32,
                false,
                false,
                now_ms,
            );
        }
        // 客户端连接请求：ID_CONNECTION_REQUEST + guid(u64 BE) + timestamp(u64 BE) + doSecurity(0) + [password]
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_CONNECTION_REQUEST);
        bs.write_u64(self.guid);
        bs.write_u64(now_ms as u64);
        bs.write_u8(0);
        self.send_raw(bs.data(), sender);
    }

    fn handle_connection_request(&mut self, data: &[u8], sender: SystemAddress, now_ms: u32) {
        let addr = PeerAddress::new(sender.binary_address, sender.port, SYSTEM_INDEX_NONE);
        let index = self
            .peer
            .get_remote_system_from_system_address(addr, true, true);
        let system_index = self
            .peer
            .get_index_from_system_address(addr, true)
            .map(|i| i as u16)
            .unwrap_or(0xFFFF);
        let Some(result) = parse_connection_request_packet(
            data,
            &[],
            self.guid,
            sender,
            system_index,
            &self.local_ip_list,
            now_ms as u64,
        ) else {
            return;
        };
        if let Some(i) = index {
            self.peer.remote_systems[i].connect_mode = result.new_connect_mode;
        }
        self.send_raw(&result.reply, sender);
    }

    fn handle_connection_accepted(&mut self, data: &[u8], sender: SystemAddress, now_ms: u32) {
        let addr = PeerAddress::new(sender.binary_address, sender.port, SYSTEM_INDEX_NONE);
        let index = self
            .peer
            .get_remote_system_from_system_address(addr, true, true);
        let mode = index
            .map(|i| self.peer.remote_systems[i].connect_mode)
            .unwrap_or(ConnectMode::NoAction);
        let Some(result) = handle_connection_request_accepted(
            data,
            mode,
            false,
            sender,
            &self.local_ip_list,
            now_ms as u64,
            &mut self.pings,
        ) else {
            return;
        };
        if !result.allowed {
            return;
        }
        let guid = index
            .map(|i| self.peer.remote_systems[i].guid.g)
            .unwrap_or(0);
        if let Some(i) = index {
            self.peer.remote_systems[i].connect_mode =
                result.new_connect_mode.unwrap_or(ConnectMode::Connected);
        }
        self.producer.push_back(PeerEvent {
            data: result.producer_packet.clone(),
            guid,
            system_address: sender,
        });
        self.send_raw(&result.new_incoming_connection, sender);
        if let Some(ping) = &result.ping_packet {
            self.send_raw(ping, sender);
        }
    }

    fn handle_new_incoming_connection(&mut self, data: &[u8], sender: SystemAddress) {
        let addr = PeerAddress::new(sender.binary_address, sender.port, SYSTEM_INDEX_NONE);
        if let Some(i) = self
            .peer
            .get_remote_system_from_system_address(addr, true, true)
        {
            if self.peer.remote_systems[i].connect_mode == ConnectMode::HandlingConnectionRequest {
                self.peer.remote_systems[i].connect_mode = ConnectMode::Connected;
                let guid = self.peer.remote_systems[i].guid.g;
                self.producer.push_back(PeerEvent {
                    data: data.to_vec(),
                    guid,
                    system_address: sender,
                });
            }
        }
    }
}

impl RakPeer for UdpRakPeer {
    fn receive(&mut self) -> Option<PeerEvent> {
        self.producer.pop_front()
    }

    /// 用户数据发送经可靠性层（尚未接入）→ 暂不支持（返回 false；后续卡）。
    fn send(
        &mut self,
        _data: &[u8],
        _priority: PacketPriority,
        _reliability: PacketReliability,
        _ordering_channel: u8,
        _target: SendTarget,
        _broadcast: bool,
    ) -> bool {
        false
    }

    fn my_guid(&self) -> u64 {
        self.guid
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn set_maximum_incoming_connections(&mut self, max: u16) {
        self.maximum_incoming_connections = max;
    }

    fn startup(&mut self, max_connections: u16, port: u16) -> bool {
        match UdpTransport::bind(port) {
            Ok(t) => {
                self.transport = Some(t);
                self.active = true;
                self.peer = PeerConnectionState::new(max_connections as usize);
                self.peer.my_guid = PeerGuid::new(self.guid, SYSTEM_INDEX_NONE);
                true
            }
            Err(_) => {
                self.transport = None;
                self.active = false;
                false
            }
        }
    }

    fn shutdown(&mut self, _graceful_ms: u32) {
        self.transport = None;
        self.active = false;
        self.requested = RequestedConnectionQueue::new();
    }

    fn connect(&mut self, host: &str, port: u16) -> bool {
        let Ok(ip) = host.parse::<Ipv4Addr>() else {
            return false;
        };
        let target = PeerAddress::new(u32::from_le_bytes(ip.octets()), port, SYSTEM_INDEX_NONE);
        self.requested.push(RequestedConnectionAttempt::new_connect(
            target,
            6,
            1000,
            self.now_ms,
        ));
        true
    }

    fn ping(&mut self, host: &str, port: u16, only_reply_on_accepting_connections: bool) {
        let Ok(ip) = host.parse::<Ipv4Addr>() else {
            return;
        };
        let mut bs = BitStream::new();
        bs.write_u8(if only_reply_on_accepting_connections {
            message_id::ID_UNCONNECTED_PING_OPEN_CONNECTIONS
        } else {
            message_id::ID_UNCONNECTED_PING
        });
        bs.write_u64(self.now_ms as u64);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        let target = SystemAddress {
            binary_address: u32::from_le_bytes(ip.octets()),
            port,
        };
        self.send_raw(bs.data(), target);
    }

    fn set_offline_ping_response(&mut self, data: &[u8]) {
        self.offline_ping_response = data.to_vec();
    }

    fn error_state(&self) -> i32 {
        self.error_state
    }

    fn set_error_state(&mut self, state: i32) {
        self.error_state = state;
    }
}
