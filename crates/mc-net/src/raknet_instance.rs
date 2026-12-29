//! 源 `network/RakNetInstance.{h,cpp}`（PORT-NET-011）—— 协议无关层（按 ADR-002 分阶段移植）。
//!
//! 本卡覆盖 `RakNetInstance` 中不依赖 RakNet 协议栈内部（`RakPeer` 的 UDP/握手/可靠性实现）的部分：
//! - `runEvents` 事件分发（`ID_*` 原生事件 → `NetEventCallback`；≥129 用户包 → `createPacket`
//!   → `read` → `handle`；`isStatusPacket || _isServer || _isLoggedIn` 门控）；
//! - 服务器列表（`handleUnconnectedPong` + `pingForHosts` 的 1000/3000ms 维护）；
//! - `send` 语义（服务器广播 / 客户端发给 `serverGuid` / 指定 guid）；
//! - `host/connect/disconnect/announceServer/stopPingForHosts/isMyLocalGuid/isProbablyBroken`
//!   的状态与对 `RakPeer` trait 的调用。
//!
//! `RakPeer` trait 对应 `RakNet::RakPeerInterface` 在本文件实际用到的调用面；真实 RakNet 子集实现
//! （UDP 套接字、offline 握手、可靠性层）属 PORT-NET-012+（ADR-002 阶段 2/3）。

use crate::bitstream::BitStream;
use crate::net_event_callback::NetEventCallback;
use crate::packet::{create_packet, login_status, packet_id, Packet};

/// 源 `APP_VERSION_STRING`（AppConstants.h）= "Demo"；`APP_IDENTIFIER = "MCCPP;" APP_VERSION_STRING ";"`
/// （RakNetInstance.cpp:12）。
pub const APP_IDENTIFIER: &str = "MCCPP;Demo;";
/// 源 `APP_IDENTIFIER_MINECON = "MCCPP;MINECON;"`（RakNetInstance.cpp:13）。
pub const APP_IDENTIFIER_MINECON: &str = "MCCPP;MINECON;";

/// 源 `DefaultMessageIDTypes`（raknet/MessageIdentifiers.h）中用到的 `ID_*` 数值。
pub mod message_id {
    pub const ID_CONNECTED_PING: u8 = 0;
    pub const ID_UNCONNECTED_PING: u8 = 1;
    pub const ID_UNCONNECTED_PING_OPEN_CONNECTIONS: u8 = 2;
    pub const ID_CONNECTED_PONG: u8 = 3;
    pub const ID_DETECT_LOST_CONNECTIONS: u8 = 4;
    pub const ID_OPEN_CONNECTION_REQUEST_1: u8 = 5;
    pub const ID_OPEN_CONNECTION_REPLY_1: u8 = 6;
    pub const ID_OPEN_CONNECTION_REQUEST_2: u8 = 7;
    pub const ID_OPEN_CONNECTION_REPLY_2: u8 = 8;
    pub const ID_CONNECTION_REQUEST: u8 = 9;
    pub const ID_OUT_OF_BAND_INTERNAL: u8 = 13;
    pub const ID_CONNECTION_REQUEST_ACCEPTED: u8 = 16;
    pub const ID_CONNECTION_ATTEMPT_FAILED: u8 = 17;
    pub const ID_ALREADY_CONNECTED: u8 = 18;
    pub const ID_NEW_INCOMING_CONNECTION: u8 = 19;
    pub const ID_NO_FREE_INCOMING_CONNECTIONS: u8 = 20;
    pub const ID_DISCONNECTION_NOTIFICATION: u8 = 21;
    pub const ID_CONNECTION_LOST: u8 = 22;
    pub const ID_CONNECTION_BANNED: u8 = 23;
    pub const ID_INVALID_PASSWORD: u8 = 24;
    pub const ID_INCOMPATIBLE_PROTOCOL_VERSION: u8 = 25;
    pub const ID_IP_RECENTLY_CONNECTED: u8 = 26;
    pub const ID_TIMESTAMP: u8 = 27;
    pub const ID_UNCONNECTED_PONG: u8 = 28;
    pub const ID_ADVERTISE_SYSTEM: u8 = 29;
    /// 源 `ID_USER_PACKET_ENUM`（MessageIdentifiers.h:396）。
    /// 源 `ID_USER_PACKET_ENUM`（MessageIdentifiers.h:396）。
    pub const ID_USER_PACKET_ENUM: u8 = 129;
}

/// 源 `PacketPriority`（raknet/PacketPriority.h:13-33）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketPriority {
    Immediate = 0,
    High = 1,
    Medium = 2,
    Low = 3,
}

/// 源 `PacketReliability`（raknet/PacketPriority.h:40-...）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketReliability {
    Unreliable = 0,
    UnreliableSequenced = 1,
    Reliable = 2,
    ReliableOrdered = 3,
    ReliableSequenced = 4,
    UnreliableWithAckReceipt = 5,
    ReliableWithAckReceipt = 6,
    ReliableOrderedWithAckReceipt = 7,
}

/// 所有 `Packet` 子类继承的默认值（源 `Packet::Packet()`：`HIGH_PRIORITY` + `RELIABLE`，
/// Packet.cpp:7-9；本工程包头中无覆写，已核对）。
pub const DEFAULT_PACKET_PRIORITY: PacketPriority = PacketPriority::High;
pub const DEFAULT_PACKET_RELIABILITY: PacketReliability = PacketReliability::Reliable;

/// 源 `RakNet::SystemAddress`（raknet/RakNetTypes.h）参与比较的字段。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SystemAddress {
    pub binary_address: u32,
    pub port: u16,
}

/// 源 `RakNet::Packet` 中本卡使用的字段：`data` 对应 `data[0..length]`（已截到实际长度）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerEvent {
    pub data: Vec<u8>,
    pub guid: u64,
    pub system_address: SystemAddress,
}

/// 源 `RakPeerInterface::Send` 的目标重载。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendTarget {
    /// `RakNet::UNASSIGNED_SYSTEM_ADDRESS`（`SystemAddress` 重载）。
    Unassigned,
    /// `const RakNetGUID guid` 重载。
    Guid(u64),
}

/// 源 `RakNet::RakPeerInterface` 在 `RakNetInstance` 内用到的调用面（ADR-002 阶段 1 接缝）。
pub trait RakPeer {
    /// 源 `Receive()`；`None` 对应 `NULL`。
    fn receive(&mut self) -> Option<PeerEvent>;

    /// 源 `Send(bitStream, priority, reliability, orderingChannel, guid/systemAddress, broadcast)`。
    ///
    /// 语义（源 `RakPeer::Send` 重载）：
    /// - `Guid(g)` + `broadcast=false`：单播给 g；
    /// - `Guid(g)` + `broadcast=true`：广播给所有已连接 remote，**排除** g
    ///   （`ServerSideNetworkHandler::redistributePacket` 用）；
    /// - `Unassigned` + `broadcast=true`：广播给所有已连接 remote。
    fn send(
        &mut self,
        data: &[u8],
        priority: PacketPriority,
        reliability: PacketReliability,
        ordering_channel: u8,
        target: SendTarget,
        broadcast: bool,
    ) -> bool;

    /// 源 `GetMyGUID()`。
    fn my_guid(&self) -> u64;

    /// 源 `IsActive()`。
    fn is_active(&self) -> bool;

    /// 源 `SetMaximumIncomingConnections(max)`。
    fn set_maximum_incoming_connections(&mut self, max: u16);

    /// 源 `Startup(maxConnections, &SocketDescriptor(port, 0), 1)`；返回 `RAKNET_STARTED`。
    fn startup(&mut self, max_connections: u16, port: u16) -> bool;

    /// 源 `Shutdown(gracefulMilliseconds)`。
    fn shutdown(&mut self, graceful_ms: u32);

    /// 源 `Connect(host, port, ...)`；返回 `CONNECTION_ATTEMPT_STARTED`。
    fn connect(&mut self, host: &str, port: u16) -> bool;

    /// 源 `Ping(host, port, onlyReplyOnAcceptingConnections)`。
    fn ping(&mut self, host: &str, port: u16, only_reply_on_accepting_connections: bool);

    /// 源 `SetOfflinePingResponse(data, length)`。
    fn set_offline_ping_response(&mut self, data: &[u8]);

    /// 源 `errorState`。
    fn error_state(&self) -> i32;
    fn set_error_state(&mut self, state: i32);
}

/// 源 `PingedCompatibleServer`（RakNetInstance.h:15-21）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingedCompatibleServer {
    pub name: String,
    pub address: SystemAddress,
    pub ping_time: u64,
    pub is_special: bool,
}

/// 源 `RakNetInstance`（RakNetInstance.h:45-99）协议无关状态与逻辑。
#[derive(Debug, Clone, Default)]
pub struct RakNetInstance {
    /// 源 `RakNet::RakNetGUID serverGuid`。
    pub server_guid: u64,
    /// 源 `ServerList availableServers`。
    pub available_servers: Vec<PingedCompatibleServer>,
    /// 源 `bool isPingingForServers`。
    pub is_pinging_for_servers: bool,
    /// 源 `int pingPort`。
    pub ping_port: i32,
    /// 源 `RakNet::TimeMS lastPingTime`。
    pub last_ping_time: u64,
    /// 源 `bool _isServer`。
    pub is_server: bool,
    /// 源 `bool _isLoggedIn`。
    pub is_logged_in: bool,
}

impl RakNetInstance {
    pub fn new() -> Self {
        RakNetInstance::default()
    }

    /// 源 `setIsLoggedIn(bool)`（:738-740）。
    pub fn set_is_logged_in(&mut self, status: bool) {
        self.is_logged_in = status;
    }

    /// 源 `host(localName, port, maxConnections = 4)`（:35-52）。
    pub fn host(
        &mut self,
        _local_name: &str,
        port: i32,
        max_connections: i32,
        peer: &mut dyn RakPeer,
    ) -> bool {
        if peer.is_active() {
            peer.shutdown(500);
        }
        let max = max_connections as u16;
        peer.set_maximum_incoming_connections(max);
        let started = peer.startup(max, port as u16);
        self.is_server = true;
        self.is_pinging_for_servers = false;
        started
    }

    /// 源 `announceServer(localName)`（:54-71）：`APP_IDENTIFIER + localName` 经
    /// `BitStream::Write(RakString)` 后作为 offline ping response。
    /// （源在 `MINECON` 宏下改用 `APP_IDENTIFIER_MINECON`；本实现固定默认 `APP_IDENTIFIER`，差异登记。）
    pub fn announce_server(&mut self, local_name: &str, peer: &mut dyn RakPeer) {
        if self.is_server && peer.is_active() {
            let connection_data = format!("{APP_IDENTIFIER}{local_name}");
            let mut bs = BitStream::new();
            bs.write_rak_string(&connection_data);
            peer.set_offline_ping_response(bs.data());
        }
    }

    /// 源 `connect(host, port)`（:73-99）：`_isLoggedIn = false`；已 active 先 `Shutdown(500)`；
    /// `Startup(4, port=0)`；成功后 `Connect(host, port)` 并返回尝试结果。
    pub fn connect(&mut self, host: &str, port: i32, peer: &mut dyn RakPeer) -> bool {
        self.is_logged_in = false;
        if peer.is_active() {
            peer.shutdown(500);
        }
        let started = peer.startup(4, 0);
        self.is_server = false;
        self.is_pinging_for_servers = false;
        if started {
            peer.connect(host, port as u16)
        } else {
            false
        }
    }

    /// 源 `disconnect()`（:101-110）。
    pub fn disconnect(&mut self, peer: &mut dyn RakPeer) {
        if peer.is_active() {
            peer.shutdown(500);
        }
        self.is_logged_in = false;
        self.is_server = false;
        self.is_pinging_for_servers = false;
    }

    /// 源 `pingForHosts(basePort)`（:112-126）。
    pub fn ping_for_hosts(&mut self, base_port: i32, peer: &mut dyn RakPeer, now_ms: u64) {
        if !peer.is_active() {
            peer.startup(4, 0);
        }
        self.is_pinging_for_servers = true;
        self.ping_port = base_port;
        self.last_ping_time = now_ms;
        for i in 0..4 {
            peer.ping("255.255.255.255", (base_port + i) as u16, true);
        }
    }

    /// 源 `stopPingForHosts()`（:128-135）。
    pub fn stop_ping_for_hosts(&mut self, peer: &mut dyn RakPeer) {
        if self.is_pinging_for_servers {
            peer.shutdown(0);
            self.is_pinging_for_servers = false;
        }
    }

    /// 源 `getServerList()`（:137-140）。
    pub fn get_server_list(&self) -> &[PingedCompatibleServer] {
        &self.available_servers
    }

    /// 源 `clearServerList()`（:142-154）。
    pub fn clear_server_list(&mut self) {
        self.available_servers.clear();
    }

    /// 源 `isProbablyBroken()`（:161-163）：`errorState < -100`。
    pub fn is_probably_broken(&self, peer: &dyn RakPeer) -> bool {
        peer.error_state() < -100
    }

    /// 源 `resetIsBroken()`（:164-166）。
    pub fn reset_is_broken(&self, peer: &mut dyn RakPeer) {
        peer.set_error_state(0);
    }

    /// 源 `isMyLocalGuid(guid)`（:168-171）：`IsActive() && GetMyGUID() == guid`。
    pub fn is_my_local_guid(&self, guid: u64, peer: &dyn RakPeer) -> bool {
        peer.is_active() && peer.my_guid() == guid
    }

    /// 源 `runEvents(NetEventCallback*)`（:173-263）。
    pub fn run_events(
        &mut self,
        mut callback: Option<&mut dyn NetEventCallback>,
        peer: &mut dyn RakPeer,
        now_ms: u64,
    ) {
        while let Some(event) = peer.receive() {
            let Some(&packet_id) = event.data.first() else {
                continue;
            };
            let payload = &event.data[1..];
            if let Some(cb) = callback.as_deref_mut() {
                if packet_id < message_id::ID_USER_PACKET_ENUM {
                    match packet_id {
                        message_id::ID_NEW_INCOMING_CONNECTION => cb.on_new_client(event.guid),
                        message_id::ID_CONNECTION_REQUEST_ACCEPTED => {
                            self.server_guid = event.guid;
                            cb.on_connect(event.guid);
                        }
                        message_id::ID_CONNECTION_ATTEMPT_FAILED => cb.on_unable_to_connect(),
                        message_id::ID_DISCONNECTION_NOTIFICATION
                        | message_id::ID_CONNECTION_LOST => cb.on_disconnect(event.guid),
                        message_id::ID_UNCONNECTED_PONG => {
                            let mut bs = BitStream::from_data(payload);
                            let _time = bs.read_u32();
                            let data = bs.read_rak_string().unwrap_or_default();
                            let mut index = self.handle_unconnected_pong(
                                &data,
                                event.system_address,
                                now_ms,
                                APP_IDENTIFIER,
                                false,
                            );
                            if index < 0 {
                                index = self.handle_unconnected_pong(
                                    &data,
                                    event.system_address,
                                    now_ms,
                                    APP_IDENTIFIER_MINECON,
                                    true,
                                );
                                if index >= 0 {
                                    self.available_servers[index as usize].is_special = true;
                                }
                            }
                        }
                        _ => {}
                    }
                } else {
                    let user_packet_id = packet_id - message_id::ID_USER_PACKET_ENUM;
                    let is_status_packet = user_packet_id <= packet_id::READY;
                    if is_status_packet || self.is_server || self.is_logged_in {
                        if let Some(mut packet) = create_packet(packet_id) {
                            let mut bs = BitStream::from_data(payload);
                            packet.read(&mut bs);
                            // 源 `ClientSideNetworkHandler::handle(LoginStatusPacket*)`（:116-120）：
                            // Success → `raknetInstance->setIsLoggedIn(true)`。Rust 借用限制下由
                            // run_events 在派发后置位（差异登记，PORT-NET-054）。
                            let login_success = matches!(
                                &packet,
                                Packet::LoginStatus(p)
                                    if !self.is_server && p.status == login_status::SUCCESS
                            );
                            packet.handle(event.guid, cb);
                            if login_success {
                                self.set_is_logged_in(true);
                            }
                        }
                    }
                }
            }
        }
        if self.is_pinging_for_servers && now_ms.saturating_sub(self.last_ping_time) > 1000 {
            let now = now_ms;
            self.available_servers
                .retain(|s| now.saturating_sub(s.ping_time) <= 3000);
            self.ping_for_hosts(self.ping_port, peer, now);
        }
    }

    /// 源 `send(Packet&)`（:265-278）：服务器广播（`UNASSIGNED_SYSTEM_ADDRESS, true`），
    /// 否则发给 `serverGuid`（`broadcast = false`）。
    pub fn send(&self, packet: &Packet, peer: &mut dyn RakPeer) {
        let mut bs = BitStream::new();
        packet.write(&mut bs);
        if self.is_server {
            peer.send(
                bs.data(),
                DEFAULT_PACKET_PRIORITY,
                DEFAULT_PACKET_RELIABILITY,
                0,
                SendTarget::Unassigned,
                true,
            );
        } else {
            peer.send(
                bs.data(),
                DEFAULT_PACKET_PRIORITY,
                DEFAULT_PACKET_RELIABILITY,
                0,
                SendTarget::Guid(self.server_guid),
                false,
            );
        }
    }

    /// 源 `send(const RakNetGUID&, Packet&)`（:280-284）。
    pub fn send_to(&self, guid: u64, packet: &Packet, peer: &mut dyn RakPeer) {
        let mut bs = BitStream::new();
        packet.write(&mut bs);
        peer.send(
            bs.data(),
            DEFAULT_PACKET_PRIORITY,
            DEFAULT_PACKET_RELIABILITY,
            0,
            SendTarget::Guid(guid),
            false,
        );
    }

    /// 源 `ServerSideNetworkHandler::redistributePacket`（:118-124）的传输动作：
    /// `rakPeer->Send(..., RakNetGUID excludeGuid, true)` 即广播给所有已连接客户端、排除 `guid`。
    pub fn send_except(&self, guid: u64, packet: &Packet, peer: &mut dyn RakPeer) {
        let mut bs = BitStream::new();
        packet.write(&mut bs);
        peer.send(
            bs.data(),
            DEFAULT_PACKET_PRIORITY,
            DEFAULT_PACKET_RELIABILITY,
            0,
            SendTarget::Guid(guid),
            true,
        );
    }

    /// 源 `handleUnconnectedPong(data, p, appid, insertAtBeginning)`（:699-736）。
    ///
    /// 前缀检查：`data.GetLength() >= appid.GetLength()` 且前 `appid` 长度字节相等，否则返回 -1。
    /// 已存在同一 `SystemAddress` → 更新 `pingTime` 与 `name`（等于 appid 长度时 name=""）并返回下标；
    /// 否则新建（`insertAtBeginning` 时插入头部并返回 0，否则追加并返回下标）。
    pub fn handle_unconnected_pong(
        &mut self,
        data: &str,
        address: SystemAddress,
        now_ms: u64,
        app_id: &str,
        insert_at_beginning: bool,
    ) -> i32 {
        let app_len = app_id.len();
        let data_bytes = data.as_bytes();
        if data_bytes.len() < app_len || &data_bytes[..app_len] != app_id.as_bytes() {
            return -1;
        }
        for (i, server) in self.available_servers.iter_mut().enumerate() {
            if server.address == address {
                server.ping_time = now_ms;
                let empty_name = data.len() == app_len;
                server.name = if empty_name {
                    String::new()
                } else {
                    String::from_utf8_lossy(&data_bytes[app_len..]).into_owned()
                };
                return i as i32;
            }
        }
        let server = PingedCompatibleServer {
            name: String::from_utf8_lossy(&data_bytes[app_len..]).into_owned(),
            address,
            ping_time: now_ms,
            is_special: false,
        };
        if insert_at_beginning {
            self.available_servers.insert(0, server);
            0
        } else {
            self.available_servers.push(server);
            (self.available_servers.len() - 1) as i32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::*;
    use std::collections::VecDeque;

    #[derive(Debug, Clone, PartialEq)]
    struct SentRecord {
        data: Vec<u8>,
        priority: PacketPriority,
        reliability: PacketReliability,
        ordering_channel: u8,
        target: SendTarget,
        broadcast: bool,
    }

    struct FakePeer {
        events: VecDeque<PeerEvent>,
        sent: Vec<SentRecord>,
        pings: Vec<(String, u16, bool)>,
        offline_ping_response: Option<Vec<u8>>,
        my_guid: u64,
        active: bool,
        error_state: i32,
        startups: Vec<(u16, u16)>,
        startup_ok: bool,
        max_incoming: u16,
        shutdowns: Vec<u32>,
        connects: Vec<(String, u16)>,
    }

    impl FakePeer {
        fn new() -> Self {
            FakePeer {
                events: VecDeque::new(),
                sent: Vec::new(),
                pings: Vec::new(),
                offline_ping_response: None,
                my_guid: 0x1234,
                active: false,
                error_state: 0,
                startups: Vec::new(),
                startup_ok: true,
                max_incoming: 0,
                shutdowns: Vec::new(),
                connects: Vec::new(),
            }
        }
    }

    impl RakPeer for FakePeer {
        fn receive(&mut self) -> Option<PeerEvent> {
            self.events.pop_front()
        }
        fn send(
            &mut self,
            data: &[u8],
            priority: PacketPriority,
            reliability: PacketReliability,
            ordering_channel: u8,
            target: SendTarget,
            broadcast: bool,
        ) -> bool {
            self.sent.push(SentRecord {
                data: data.to_vec(),
                priority,
                reliability,
                ordering_channel,
                target,
                broadcast,
            });
            true
        }
        fn my_guid(&self) -> u64 {
            self.my_guid
        }
        fn is_active(&self) -> bool {
            self.active
        }
        fn set_maximum_incoming_connections(&mut self, max: u16) {
            self.max_incoming = max;
        }
        fn startup(&mut self, max_connections: u16, port: u16) -> bool {
            self.startups.push((max_connections, port));
            self.active = self.startup_ok;
            self.startup_ok
        }
        fn shutdown(&mut self, graceful_ms: u32) {
            self.shutdowns.push(graceful_ms);
            self.active = false;
        }
        fn connect(&mut self, host: &str, port: u16) -> bool {
            self.connects.push((host.to_string(), port));
            true
        }
        fn ping(&mut self, host: &str, port: u16, only_reply_on_accepting_connections: bool) {
            self.pings
                .push((host.to_string(), port, only_reply_on_accepting_connections));
        }
        fn set_offline_ping_response(&mut self, data: &[u8]) {
            self.offline_ping_response = Some(data.to_vec());
        }
        fn error_state(&self) -> i32 {
            self.error_state
        }
        fn set_error_state(&mut self, state: i32) {
            self.error_state = state;
        }
    }

    struct Recorder {
        log: Vec<String>,
    }

    impl Recorder {
        fn new() -> Self {
            Recorder { log: Vec::new() }
        }
    }

    impl NetEventCallback for Recorder {
        fn on_new_client(&mut self, client_guid: u64) {
            self.log.push(format!("new:{client_guid}"));
        }
        fn on_connect(&mut self, host_guid: u64) {
            self.log.push(format!("connect:{host_guid}"));
        }
        fn on_unable_to_connect(&mut self) {
            self.log.push("unable".to_string());
        }
        fn on_disconnect(&mut self, guid: u64) {
            self.log.push(format!("disconnect:{guid}"));
        }
        fn handle_message(&mut self, source: u64, packet: &MessagePacket) {
            self.log.push(format!("msg:{source}:{}", packet.message));
        }
        fn handle_ready(&mut self, source: u64, packet: &ReadyPacket) {
            self.log.push(format!("ready:{source}:{}", packet.type_));
        }
    }

    fn event(id: u8, payload: &[u8], guid: u64) -> PeerEvent {
        let mut data = vec![id];
        data.extend_from_slice(payload);
        PeerEvent {
            data,
            guid,
            system_address: SystemAddress {
                binary_address: 0,
                port: 0,
            },
        }
    }

    #[test]
    fn run_events_native_ids_dispatch() {
        let mut instance = RakNetInstance::new();
        let mut peer = FakePeer::new();
        peer.events
            .push_back(event(message_id::ID_NEW_INCOMING_CONNECTION, &[], 11));
        peer.events
            .push_back(event(message_id::ID_CONNECTION_REQUEST_ACCEPTED, &[], 22));
        peer.events
            .push_back(event(message_id::ID_CONNECTION_ATTEMPT_FAILED, &[], 33));
        peer.events
            .push_back(event(message_id::ID_DISCONNECTION_NOTIFICATION, &[], 44));
        peer.events
            .push_back(event(message_id::ID_CONNECTION_LOST, &[], 55));
        let mut cb = Recorder::new();
        instance.run_events(Some(&mut cb), &mut peer, 0);
        assert_eq!(
            instance.server_guid, 22,
            "CONNECTION_REQUEST_ACCEPTED 记录 serverGuid"
        );
        assert_eq!(
            cb.log,
            vec![
                "new:11",
                "connect:22",
                "unable",
                "disconnect:44",
                "disconnect:55"
            ]
        );
        assert!(peer.events.is_empty(), "事件已全部消费");
    }

    #[test]
    fn run_events_user_packets_gated_by_status_or_logged_in_or_server() {
        let msg = Packet::Message(MessagePacket {
            message: "hi".to_string(),
        });
        let mut bs = BitStream::new();
        msg.write(&mut bs);
        let msg_bytes = bs.data().to_vec();
        assert_eq!(msg_bytes[0], ID_USER_PACKET_ENUM + packet_id::MESSAGE);

        // 未登录且非服务器：非状态包被忽略
        let mut instance = RakNetInstance::new();
        let mut peer = FakePeer::new();
        peer.events.push_back(PeerEvent {
            data: msg_bytes.clone(),
            guid: 7,
            system_address: SystemAddress::default(),
        });
        let mut cb = Recorder::new();
        instance.run_events(Some(&mut cb), &mut peer, 0);
        assert!(cb.log.is_empty(), "未登录忽略 PACKET_MESSAGE");

        // 登录后：分发并 read
        instance.set_is_logged_in(true);
        peer.events.push_back(PeerEvent {
            data: msg_bytes.clone(),
            guid: 7,
            system_address: SystemAddress::default(),
        });
        instance.run_events(Some(&mut cb), &mut peer, 0);
        assert_eq!(cb.log, vec!["msg:7:hi".to_string()]);

        // 状态包（user id <= PACKET_READY=3）即使未登录也分发
        let mut instance2 = RakNetInstance::new();
        let ready = Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        });
        let mut bs = BitStream::new();
        ready.write(&mut bs);
        peer.events.push_back(PeerEvent {
            data: bs.data().to_vec(),
            guid: 8,
            system_address: SystemAddress::default(),
        });
        let mut cb2 = Recorder::new();
        instance2.run_events(Some(&mut cb2), &mut peer, 0);
        assert_eq!(cb2.log, vec!["ready:8:1".to_string()]);

        // 服务器模式：非状态包也分发（无需登录）
        let mut instance3 = RakNetInstance::new();
        instance3.is_server = true;
        peer.events.push_back(PeerEvent {
            data: msg_bytes,
            guid: 9,
            system_address: SystemAddress::default(),
        });
        let mut cb3 = Recorder::new();
        instance3.run_events(Some(&mut cb3), &mut peer, 0);
        assert_eq!(cb3.log, vec!["msg:9:hi".to_string()]);
    }

    #[test]
    fn run_events_without_callback_drains_events() {
        let mut instance = RakNetInstance::new();
        let mut peer = FakePeer::new();
        peer.events
            .push_back(event(message_id::ID_CONNECTION_REQUEST_ACCEPTED, &[], 22));
        instance.run_events(None, &mut peer, 0);
        assert_eq!(instance.server_guid, 0, "无 callback 不更新 serverGuid");
        assert!(peer.events.is_empty(), "仍消费事件");
    }

    fn pong_payload(time: u32, text: &str) -> Vec<u8> {
        let mut bs = BitStream::new();
        bs.write_u32(time);
        bs.write_rak_string(text);
        bs.data().to_vec()
    }

    #[test]
    fn unconnected_pong_maintains_server_list() {
        let mut instance = RakNetInstance::new();
        let mut peer = FakePeer::new();
        let addr_a = SystemAddress {
            binary_address: 0x0100_007f,
            port: 19132,
        };
        let addr_b = SystemAddress {
            binary_address: 0x0100_007f,
            port: 19133,
        };
        peer.events.push_back(PeerEvent {
            data: {
                let mut d = vec![message_id::ID_UNCONNECTED_PONG];
                d.extend_from_slice(&pong_payload(123, "MCCPP;Demo;Alpha"));
                d
            },
            guid: 0,
            system_address: addr_a,
        });
        // MINECON 前缀 → 插到头部并标 is_special
        peer.events.push_back(PeerEvent {
            data: {
                let mut d = vec![message_id::ID_UNCONNECTED_PONG];
                d.extend_from_slice(&pong_payload(456, "MCCPP;MINECON;Special"));
                d
            },
            guid: 0,
            system_address: addr_b,
        });
        let mut cb = Recorder::new();
        instance.run_events(Some(&mut cb), &mut peer, 1000);
        assert_eq!(instance.available_servers.len(), 2);
        assert_eq!(instance.available_servers[0].name, "Special");
        assert!(instance.available_servers[0].is_special);
        assert_eq!(instance.available_servers[0].address, addr_b);
        assert_eq!(instance.available_servers[1].name, "Alpha");
        assert!(!instance.available_servers[1].is_special);
        assert_eq!(instance.available_servers[1].ping_time, 1000);

        // 同地址再 pong：更新 name/ping_time，不新增
        peer.events.push_back(PeerEvent {
            data: {
                let mut d = vec![message_id::ID_UNCONNECTED_PONG];
                d.extend_from_slice(&pong_payload(789, "MCCPP;Demo;Renamed"));
                d
            },
            guid: 0,
            system_address: addr_a,
        });
        // 源把 unconnected pong 处理放在 `if (callback)` 内，故这里必须传回调
        instance.run_events(Some(&mut cb), &mut peer, 2000);
        assert_eq!(instance.available_servers.len(), 2);
        assert_eq!(instance.available_servers[1].name, "Renamed");
        assert_eq!(instance.available_servers[1].ping_time, 2000);

        // 前缀不匹配：忽略
        peer.events.push_back(PeerEvent {
            data: {
                let mut d = vec![message_id::ID_UNCONNECTED_PONG];
                d.extend_from_slice(&pong_payload(1, "Other;prefix"));
                d
            },
            guid: 0,
            system_address: SystemAddress {
                binary_address: 1,
                port: 1,
            },
        });
        instance.run_events(Some(&mut cb), &mut peer, 3000);
        assert_eq!(instance.available_servers.len(), 2);
    }

    #[test]
    fn handle_unconnected_pong_prefix_and_empty_name() {
        let mut instance = RakNetInstance::new();
        let addr = SystemAddress {
            binary_address: 10,
            port: 20,
        };
        assert_eq!(
            instance.handle_unconnected_pong("MCCPP;Demo;", addr, 5, APP_IDENTIFIER, false),
            0
        );
        assert_eq!(instance.available_servers[0].name, "", "等长前缀 → 空名字");
        assert_eq!(
            instance.handle_unconnected_pong("MCCP", addr, 5, APP_IDENTIFIER, false),
            -1
        );
        assert_eq!(
            instance.handle_unconnected_pong("MCCPP;Other;X", addr, 5, APP_IDENTIFIER, false),
            -1
        );
        // 前缀相等但更长（数据更长）→ 正常
        let addr2 = SystemAddress {
            binary_address: 11,
            port: 21,
        };
        assert_eq!(
            instance.handle_unconnected_pong(
                "MCCPP;Demo;My World",
                addr2,
                7,
                APP_IDENTIFIER,
                false
            ),
            1
        );
        assert_eq!(instance.available_servers[1].name, "My World");
        assert_eq!(instance.available_servers[1].ping_time, 7);
        // 插入头部
        let addr3 = SystemAddress {
            binary_address: 12,
            port: 22,
        };
        assert_eq!(
            instance.handle_unconnected_pong(
                "MCCPP;MINECON;S",
                addr3,
                8,
                APP_IDENTIFIER_MINECON,
                true
            ),
            0
        );
        assert_eq!(instance.available_servers.len(), 3);
        assert_eq!(instance.available_servers[0].address, addr3);
    }

    #[test]
    fn send_uses_broadcast_or_server_guid() {
        let mut instance = RakNetInstance::new();
        let mut peer = FakePeer::new();
        instance.server_guid = 0xabc;
        let msg = Packet::Message(MessagePacket {
            message: "hello".to_string(),
        });
        let mut bs = BitStream::new();
        msg.write(&mut bs);
        let expect_bytes = bs.data().to_vec();

        // 客户端：发给 serverGuid，broadcast=false
        instance.send(&msg, &mut peer);
        assert_eq!(peer.sent.len(), 1);
        let rec = &peer.sent[0];
        assert_eq!(rec.data, expect_bytes);
        assert_eq!(rec.priority, PacketPriority::High);
        assert_eq!(rec.reliability, PacketReliability::Reliable);
        assert_eq!(rec.ordering_channel, 0);
        assert_eq!(rec.target, SendTarget::Guid(0xabc));
        assert!(!rec.broadcast);

        // 服务器：UNASSIGNED + broadcast=true
        instance.is_server = true;
        instance.send(&msg, &mut peer);
        assert_eq!(peer.sent.len(), 2);
        assert_eq!(peer.sent[1].target, SendTarget::Unassigned);
        assert!(peer.sent[1].broadcast);
        assert_eq!(peer.sent[1].data, expect_bytes);

        // send_to(guid)：指定 guid，broadcast=false（与 is_server 无关）
        instance.send_to(0x55, &msg, &mut peer);
        assert_eq!(peer.sent.len(), 3);
        assert_eq!(peer.sent[2].target, SendTarget::Guid(0x55));
        assert!(!peer.sent[2].broadcast);
    }

    #[test]
    fn ping_for_hosts_and_expiry_in_run_events() {
        let mut instance = RakNetInstance::new();
        let mut peer = FakePeer::new();
        assert!(!peer.is_active());
        instance.ping_for_hosts(19132, &mut peer, 1000);
        assert!(
            peer.is_active(),
            "未激活时 pingForHosts 会先 Startup(4, port=0)"
        );
        assert_eq!(peer.startups, vec![(4, 0)]);
        assert!(instance.is_pinging_for_servers);
        assert_eq!(instance.ping_port, 19132);
        assert_eq!(instance.last_ping_time, 1000);
        assert_eq!(peer.pings.len(), 4);
        for (i, p) in peer.pings.iter().enumerate() {
            assert_eq!(p.0, "255.255.255.255");
            assert_eq!(p.1 as i32, 19132 + i as i32);
            assert!(p.2);
        }

        // 距离上次 ping 不超过 1000ms → 不重发
        instance.run_events(None, &mut peer, 2000);
        assert_eq!(peer.pings.len(), 4);

        // 超过 1000ms → 清理 >3000ms 未响应的服务器并重发 4 个 ping
        instance.available_servers.push(PingedCompatibleServer {
            name: "old".to_string(),
            address: SystemAddress::default(),
            ping_time: 0,
            is_special: false,
        });
        instance.available_servers.push(PingedCompatibleServer {
            name: "fresh".to_string(),
            address: SystemAddress::default(),
            ping_time: 3500,
            is_special: false,
        });
        instance.run_events(None, &mut peer, 3501);
        assert_eq!(instance.available_servers.len(), 1);
        assert_eq!(instance.available_servers[0].name, "fresh");
        assert_eq!(peer.pings.len(), 8);
        assert_eq!(instance.last_ping_time, 3501);
    }

    #[test]
    fn host_connect_disconnect_and_announce() {
        let mut instance = RakNetInstance::new();
        let mut peer = FakePeer::new();
        assert!(instance.host("My Server", 19132, 4, &mut peer));
        assert!(instance.is_server);
        assert!(!instance.is_pinging_for_servers);
        assert_eq!(peer.max_incoming, 4);
        assert_eq!(peer.startups, vec![(4, 19132)]);
        assert!(peer.is_active());

        // announceServer：is_server && active → offline ping response = RakString(APP_IDENTIFIER+name)
        instance.announce_server("My Server", &mut peer);
        let mut bs = BitStream::new();
        bs.write_rak_string("MCCPP;Demo;My Server");
        assert_eq!(peer.offline_ping_response.as_deref(), Some(bs.data()));

        // 非服务器 → 不设置
        let mut peer2 = FakePeer::new();
        peer2.active = true;
        let mut instance2 = RakNetInstance::new();
        instance2.is_server = false;
        instance2.announce_server("X", &mut peer2);
        assert!(peer2.offline_ping_response.is_none());

        // host 时若已 active → 先 Shutdown(500)
        instance.host("again", 19133, 2, &mut peer);
        assert_eq!(peer.shutdowns, vec![500]);

        // connect：登录标志清、isServer=false、Startup(4, 0) → Connect(host, port)
        let mut instance3 = RakNetInstance::new();
        instance3.is_server = true;
        instance3.is_logged_in = true;
        instance3.is_pinging_for_servers = true;
        let mut peer3 = FakePeer::new();
        assert!(instance3.connect("127.0.0.1", 19132, &mut peer3));
        assert!(!instance3.is_logged_in);
        assert!(!instance3.is_server);
        assert!(!instance3.is_pinging_for_servers);
        assert_eq!(peer3.startups, vec![(4, 0)]);
        assert_eq!(peer3.connects, vec![("127.0.0.1".to_string(), 19132)]);

        // connect 失败路径：Startup 失败 → 不调用 Connect
        let mut peer4 = FakePeer::new();
        peer4.startup_ok = false;
        let mut instance4 = RakNetInstance::new();
        assert!(!instance4.connect("127.0.0.1", 19132, &mut peer4));
        assert!(peer4.connects.is_empty());

        // disconnect：active → Shutdown(500)；清标志
        let mut instance5 = RakNetInstance::new();
        let mut peer5 = FakePeer::new();
        peer5.active = true;
        instance5.is_server = true;
        instance5.is_logged_in = true;
        instance5.is_pinging_for_servers = true;
        instance5.disconnect(&mut peer5);
        assert_eq!(peer5.shutdowns, vec![500]);
        assert!(!instance5.is_server);
        assert!(!instance5.is_logged_in);
        assert!(!instance5.is_pinging_for_servers);

        // stopPingForHosts：仅当在 ping 时 Shutdown(0)
        let mut instance6 = RakNetInstance::new();
        let mut peer6 = FakePeer::new();
        peer6.active = true;
        instance6.is_pinging_for_servers = true;
        instance6.stop_ping_for_hosts(&mut peer6);
        assert_eq!(peer6.shutdowns, vec![0]);
        assert!(!instance6.is_pinging_for_servers);
    }

    #[test]
    fn local_guid_and_broken_state() {
        let mut instance = RakNetInstance::new();
        let mut peer = FakePeer::new();
        assert!(
            !instance.is_my_local_guid(0x1234, &peer),
            "未 active → false"
        );
        peer.active = true;
        assert!(instance.is_my_local_guid(0x1234, &peer));
        assert!(!instance.is_my_local_guid(0x9999, &peer));

        peer.error_state = -100;
        assert!(!instance.is_probably_broken(&peer), "-100 不算 broken");
        peer.error_state = -101;
        assert!(instance.is_probably_broken(&peer));
        instance.reset_is_broken(&mut peer);
        assert_eq!(peer.error_state, 0);
        assert!(!instance.is_probably_broken(&peer));

        // server list 访问器
        assert!(instance.get_server_list().is_empty());
        instance.available_servers.push(PingedCompatibleServer {
            name: "A".to_string(),
            address: SystemAddress::default(),
            ping_time: 1,
            is_special: false,
        });
        assert_eq!(instance.get_server_list().len(), 1);
        instance.clear_server_list();
        assert!(instance.get_server_list().is_empty());
    }
}
