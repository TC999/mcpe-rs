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

use std::collections::{HashMap, VecDeque};
use std::net::Ipv4Addr;

use crate::bitstream::BitStream;
use crate::raknet::ack::SendAcksState;
use crate::raknet::ban_list::BanList;
use crate::raknet::connection_accepted::{
    handle_connection_request_accepted, PingTracker, MAXIMUM_NUMBER_OF_INTERNAL_IDS,
};
use crate::raknet::connection_request::parse_connection_request_packet;
use crate::raknet::connection_state::{
    ConnectMode, PeerAddress, PeerConnectionState, PeerGuid, SYSTEM_INDEX_NONE,
};
use crate::raknet::datagram::{DatagramHeaderFormat, RangeList};
use crate::raknet::offline::{
    is_offline_message, out_of_band_delivery, unconnected_ping_response, unconnected_pong_delivery,
    OFFLINE_MESSAGE_DATA_ID,
};
use crate::raknet::offline_handshake::{
    build_request_2, handle_open_connection_request_1, parse_reply_1, parse_reply_2,
    parse_request_2, resolve_request_2,
};
use crate::raknet::ordered_receive::{OrderedReceiveAction, OrderedReceiveState};
use crate::raknet::receive_window::{ReceiveWindowResult, ReceivedPacketWindow};
use crate::raknet::reliability::{
    create_internal_packet_from_bit_stream, write_to_bit_stream, InternalPacket, NO_MESSAGE_NUMBER,
    RELIABLE, RELIABLE_ORDERED, RELIABLE_ORDERED_WITH_ACK_RECEIPT, RELIABLE_SEQUENCED,
    RELIABLE_WITH_ACK_RECEIPT, UNRELIABLE,
};
use crate::raknet::requested_connection::{
    RequestedConnectionAttempt, RequestedConnectionQueue, RetryAction,
};
use crate::raknet::send_layer::{SendLayerState, DEFAULT_MTU_SIZE, HIGH_PRIORITY};
use crate::raknet::send_state::NUMBER_OF_PRIORITIES;
use crate::raknet::split::SplitPacketReassembler;
use crate::raknet_instance::message_id;
use crate::raknet_instance::{
    PacketPriority, PacketReliability, PeerEvent, RakPeer, SendTarget, SystemAddress,
};
use crate::udp_transport::UdpTransport;

/// 等待 ACK 的可靠消息（源 `ResendList`/`resendBuffer`/`datagramHistory` 的简化单表模型）。
#[derive(Debug, Clone)]
struct PendingReliable {
    datagram_number: u32,
    message_number: u32,
    ordering_index: u32,
    sequencing_index: u32,
    payload: Vec<u8>,
    data_bit_length: u32,
    reliability: u8,
    ordering_channel: u8,
    split_packet_count: u32,
    split_packet_id: u16,
    split_packet_index: u32,
    target: SystemAddress,
    sent_at: u32,
}

/// 重发超时（简化：源 resend list 的 `nextActionTime` 依赖 RTO；本卡固定 500ms）。
const RESEND_TIMEOUT_MS: u32 = 500;
/// 源 `defaultTimeoutTime`（RakPeer.cpp:241；非 _DEBUG 构建 = 10000ms；_DEBUG 的 30000ms 未区分）。
const DEFAULT_TIMEOUT_TIME: u64 = 10000;
/// 源 `RunUpdateCycle` 握手态超时常量（:5367，`10000`）。
const HANDSHAKE_TIMEOUT_MS: u64 = 10000;

/// 一个 remote 的可靠性层状态（源每个 `RemoteSystemStruct` 内嵌一个 `reliabilityLayer`；
/// 本卡按对端地址 `(binary_address, port)` 分桶，支持多连接互相隔离）。
struct RemoteReliability {
    /// 源 `hasReceivedPacketQueue` 窗口（PORT-NET-021）。
    window: ReceivedPacketWindow,
    /// 源 `orderingReadIndex`/`orderingHeaps`（PORT-NET-022）。
    ordered_rx: OrderedReceiveState,
    /// 源 `acknowlegements`（`SendAcksState`：ACK 报文组装；PORT-NET-028）。
    ack_state: SendAcksState,
    /// 源 `ReliabilityLayer` 发送侧（`OrderingWriteState` + heap + 分片；PORT-NET-020/024）。
    send_layer: SendLayerState,
    /// 源 `splitPacketChannelList`（分片重组；PORT-NET-019）。
    reassembler: SplitPacketReassembler,
    /// 源 `pingAndClockDifferential` 等（PORT-NET-037）。
    pings: PingTracker,
    /// 源 `congestionManager.GetAndIncrementNextDatagramSequenceNumber`。
    next_datagram_number: u32,
    /// 源 `sendReliableMessageNumberIndex`。
    next_reliable_message_number: u32,
    /// 等待 ACK 的可靠消息（简化单表）。
    pending: Vec<PendingReliable>,
    /// 源 `outgoingPacketBuffer` 中的消息本体（按 `(weight, priority)` 匹配堆项，等待 flush 打包）。
    outgoing: HashMap<(u64, u8), VecDeque<InternalPacket>>,
    /// 源 `timeLastDatagramArrived`（`RakNet::TimeMS` u32）：最近收到数据报的时间（Reset/接收时更新）。
    time_last_datagram_arrived: u32,
}

impl RemoteReliability {
    fn new(now_ms: u32) -> Self {
        RemoteReliability {
            window: ReceivedPacketWindow::new(),
            ordered_rx: OrderedReceiveState::new(),
            ack_state: SendAcksState::new(DEFAULT_MTU_SIZE),
            send_layer: SendLayerState::new(DEFAULT_MTU_SIZE),
            reassembler: SplitPacketReassembler::new(),
            pings: PingTracker::default(),
            next_datagram_number: 0,
            next_reliable_message_number: 0,
            pending: Vec::new(),
            outgoing: HashMap::new(),
            time_last_datagram_arrived: now_ms,
        }
    }

    fn next_datagram(&mut self) -> u32 {
        let v = self.next_datagram_number & 0x00FF_FFFF;
        self.next_datagram_number = (v + 1) & 0x00FF_FFFF;
        v
    }
}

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
    producer: VecDeque<PeerEvent>,
    local_ip_list: [SystemAddress; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
    now_ms: u32,
    /// 每 remote 的可靠性层状态（key = (binary_address, port)）。
    reliability: HashMap<(u32, u16), RemoteReliability>,
    /// 源 `RakPeer::occasionalPing`（默认 false；见 `SetOccasionalPing`）。
    pub occasional_ping: bool,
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
            producer: VecDeque::new(),
            local_ip_list: [SystemAddress {
                binary_address: 0,
                port: 0,
            }; MAXIMUM_NUMBER_OF_INTERNAL_IDS],
            now_ms: 0,
            reliability: HashMap::new(),
            occasional_ping: false,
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

        // 源 RunUpdateCycle 的 per-remote 周期段（心跳/失败检查/ping 调度）
        self.update_remote_health(now_ms);

        // 简化重发：对每个 remote 的 pending，超过 RESEND_TIMEOUT_MS 未 ACK 的可靠消息重新封装发送
        let transport = &self.transport;
        for state in self.reliability.values_mut() {
            let expired: Vec<usize> = state
                .pending
                .iter()
                .enumerate()
                .filter(|(_, p)| now_ms.wrapping_sub(p.sent_at) >= RESEND_TIMEOUT_MS)
                .map(|(i, _)| i)
                .collect();
            for i in expired {
                let p = state.pending[i].clone();
                let datagram_number = state.next_datagram();
                Self::send_pending_via(transport, &p, datagram_number);
                if let Some(slot) = state.pending.get_mut(i) {
                    slot.datagram_number = datagram_number;
                    slot.sent_at = now_ms;
                }
            }
        }

        // 源 `Update`：把发送缓冲按权重打包成数据报发出
        self.flush_outgoing(now_ms);
    }

    /// 源 `ReliabilityLayer::AckTimeout(curTime)`（ReliabilityLayer.cpp:3225-3230）：
    /// `(timeLastDatagramArrived - curTime) > 10000 && curTime - timeLastDatagramArrived > timeoutTime`
    /// （`RakNet::TimeMS` u32 回绕算术，逐字复刻）。
    fn ack_timeout(time_last_datagram_arrived: u32, cur_time: u32, timeout_time: u32) -> bool {
        time_last_datagram_arrived.wrapping_sub(cur_time) > 10000
            && cur_time.wrapping_sub(time_last_datagram_arrived) > timeout_time
    }

    /// 源 `RunUpdateCycle` 的 per-remote 周期段（RakPeer.cpp:5343-5417 子集）：
    /// 1) 心跳：CONNECTED 且 `timeMS > lastReliableSend && timeMS - lastReliableSend > timeoutTime/2`
    ///    （`defaultTimeoutTime = 10000`，:241）且该 remote 无未确认可靠消息（`messagesInResendBuffer == 0`）→
    ///    `PingInternal(..., RELIABLE)`（`ID_CONNECTED_PING + GetTime()`）→ `lastReliableSend = timeMS`；
    /// 2) 失败检查（子集）：`connectMode ∈ {REQUESTED_CONNECTION, HANDLING_CONNECTION_REQUEST, UNVERIFIED_SENDER}`
    ///    且 `timeMS > connectionTime && timeMS - connectionTime > 10000`（:5367）→ 按 mode 投递
    ///    `ID_CONNECTION_ATTEMPT_FAILED` / `ID_CONNECTION_LOST` / `ID_DISCONNECTION_NOTIFICATION`（:5375-5399）→ 关闭连接；
    /// 3) ping 调度（:5410-5417）：CONNECTED 且 `timeMS > nextPingTime && (occasionalPing || lowestPing == 65535)` →
    ///    `nextPingTime = timeMS + 5000` + `PingInternal(..., UNRELIABLE)`。
    fn update_remote_health(&mut self, now_ms: u32) {
        let now = now_ms as u64;
        let len = self.peer.remote_systems.len();
        for i in 0..len {
            if !self.peer.remote_systems[i].is_active {
                continue;
            }
            let rs = self.peer.remote_systems[i];
            let addr = SystemAddress {
                binary_address: rs.system_address.binary_address,
                port: rs.system_address.port,
            };
            let key = Self::remote_key(addr);
            // 1) 心跳可靠 ping
            if rs.connect_mode == ConnectMode::Connected
                && now > rs.last_reliable_send
                && now - rs.last_reliable_send > DEFAULT_TIMEOUT_TIME / 2
            {
                let no_pending = self
                    .reliability
                    .get(&key)
                    .map(|st| st.pending.is_empty())
                    .unwrap_or(true);
                if no_pending {
                    let mut bs = BitStream::new();
                    bs.write_u8(message_id::ID_CONNECTED_PING);
                    bs.write_u64(now);
                    let payload = bs.data().to_vec();
                    let _ = self.send_internal(&payload, 0, RELIABLE, 0, addr, now_ms);
                    self.peer.remote_systems[i].last_reliable_send = now;
                }
            }
            // 2) 失败检查：握手态 10s 超时（:5367）或 死连接（源 `ReliabilityLayer::IsDeadConnection`：
            //    `messagesInResendBuffer != 0 && AckTimeout(time)`，ReliabilityLayer.cpp:1679-1692）
            let dead_connection = self.reliability.get(&key).is_some_and(|st| {
                !st.pending.is_empty()
                    && Self::ack_timeout(
                        st.time_last_datagram_arrived,
                        now_ms,
                        DEFAULT_TIMEOUT_TIME as u32,
                    )
            });
            let handshake_timed_out = matches!(
                rs.connect_mode,
                ConnectMode::RequestedConnection
                    | ConnectMode::HandlingConnectionRequest
                    | ConnectMode::UnverifiedSender
            ) && now > rs.connection_time
                && now - rs.connection_time > HANDSHAKE_TIMEOUT_MS;
            if dead_connection || handshake_timed_out {
                if matches!(
                    rs.connect_mode,
                    ConnectMode::Connected
                        | ConnectMode::RequestedConnection
                        | ConnectMode::DisconnectAsap
                        | ConnectMode::DisconnectOnNoAck
                ) {
                    let id = match rs.connect_mode {
                        ConnectMode::RequestedConnection => {
                            message_id::ID_CONNECTION_ATTEMPT_FAILED
                        }
                        ConnectMode::Connected => message_id::ID_CONNECTION_LOST,
                        _ => message_id::ID_DISCONNECTION_NOTIFICATION,
                    };
                    self.producer.push_back(PeerEvent {
                        data: vec![id],
                        guid: rs.guid.g,
                        system_address: addr,
                    });
                }
                // 简化 CloseConnectionInternal：槽位失活 + 清可靠性状态
                self.close_connection_internal(i);
                continue;
            }
            // 3) ping 调度
            let lowest_ping = self
                .reliability
                .get(&key)
                .map(|st| st.pings.lowest_ping)
                .unwrap_or(0xFFFF);
            if rs.connect_mode == ConnectMode::Connected
                && now > rs.next_ping_time
                && (self.occasional_ping || lowest_ping == 0xFFFF)
            {
                self.peer.remote_systems[i].next_ping_time = now + 5000;
                let mut bs = BitStream::new();
                bs.write_u8(message_id::ID_CONNECTED_PING);
                bs.write_u64(now);
                let payload = bs.data().to_vec();
                let _ = self.send_internal(&payload, 0, UNRELIABLE, 0, addr, now_ms);
            }
        }
    }

    /// 简化 `CloseConnectionInternal`：槽位释放（is_active=false、connect_mode=NoAction、清地址/guid）
    /// 并移除该 remote 的可靠性状态（源还有 DISCONNECTION_NOTIFICATION 发送/activeSystemList 维护等，未建模）。
    fn close_connection_internal(&mut self, index: usize) {
        let rs = &mut self.peer.remote_systems[index];
        let addr = SystemAddress {
            binary_address: rs.system_address.binary_address,
            port: rs.system_address.port,
        };
        rs.is_active = false;
        rs.connect_mode = ConnectMode::NoAction;
        rs.system_address = PeerAddress::unassigned();
        rs.guid = PeerGuid::unassigned();
        self.reliability.remove(&Self::remote_key(addr));
    }

    /// 源 `RakPeer::SetOccasionalPing`：设置 `occasionalPing`。
    pub fn set_occasional_ping(&mut self, occasional_ping: bool) {
        self.occasional_ping = occasional_ping;
    }

    fn remote_key(addr: SystemAddress) -> (u32, u16) {
        (addr.binary_address, addr.port)
    }

    /// 取/建对端地址对应的可靠性层状态（源：每个 `RemoteSystemStruct` 内嵌一个 `reliabilityLayer`）。
    /// 首次创建时 `time_last_datagram_arrived = now_ms`（源 `Reset` 的 `GetTimeMS()` 初值）。
    fn remote_state_mut(&mut self, addr: SystemAddress, now_ms: u32) -> &mut RemoteReliability {
        self.reliability
            .entry(Self::remote_key(addr))
            .or_insert_with(|| RemoteReliability::new(now_ms))
    }

    /// 源 `Resend`/`Update` 重发路径的单条封装（不借用 self，便于遍历 remote 状态时调用）：
    /// 用给定 datagram_number 重新序列化该 pending 内部包（同 reliability/消息号/顺序索引/分片元数据/数据）并发送。
    fn send_pending_via(
        transport: &Option<UdpTransport>,
        p: &PendingReliable,
        datagram_number: u32,
    ) {
        let packet = InternalPacket {
            reliability: p.reliability,
            data_bit_length: p.data_bit_length,
            data: p.payload.clone(),
            reliable_message_number: p.message_number,
            ordering_index: p.ordering_index,
            sequencing_index: p.sequencing_index,
            ordering_channel: p.ordering_channel,
            split_packet_count: p.split_packet_count,
            split_packet_id: p.split_packet_id,
            split_packet_index: p.split_packet_index,
        };
        let mut bs = BitStream::new();
        DatagramHeaderFormat {
            datagram_number,
            ..Default::default()
        }
        .serialize(&mut bs);
        write_to_bit_stream(&packet, &mut bs);
        if let Some(t) = transport {
            let _ = t.send_to(bs.data(), p.target);
        }
    }

    /// 源 NAK 路径（触发立即重发，复用原 datagram_number；刷新 sent_at；PORT-NET-043/044）。
    fn resend_nak_ranges(
        state: &mut RemoteReliability,
        transport: &Option<UdpTransport>,
        ranges: &RangeList,
        now_ms: u32,
    ) {
        let mut matched: Vec<usize> = Vec::new();
        for &(min, max) in &ranges.ranges {
            let mut in_range: Vec<(u32, usize)> = state
                .pending
                .iter()
                .enumerate()
                .filter(|(_, p)| p.datagram_number >= min && p.datagram_number <= max)
                .map(|(i, p)| (p.datagram_number, i))
                .collect();
            in_range.sort_by_key(|&(dn, _)| dn);
            matched.extend(in_range.into_iter().map(|(_, i)| i));
        }
        for i in matched {
            let p = state.pending[i].clone();
            let datagram_number = p.datagram_number;
            Self::send_pending_via(transport, &p, datagram_number);
            if let Some(slot) = state.pending.get_mut(i) {
                slot.sent_at = now_ms;
            }
        }
    }

    fn send_raw(&self, data: &[u8], target: SystemAddress) {
        if let Some(t) = &self.transport {
            let _ = t.send_to(data, target);
        }
    }

    /// 把一条内部消息经 `SendLayerState::send`（源 `ReliabilityLayer::Send` :1442-1586：reliability/priority/
    /// channel 修正、分片与 reliability 升级、写索引分配、堆权重）封装为数据报发送：
    /// 每个分片（或整条消息）各自一个 datagram，且每片分配各自可靠消息号（源 `Update` :1957）。
    /// 可靠性层状态取**目标对端**的 per-remote 状态（源每个 remoteSystem 内嵌 reliabilityLayer）。
    /// `priority` 为源枚举值（`IMMEDIATE_PRIORITY=0`/`HIGH_PRIORITY=1`）；返回是否有数据被接受。
    fn send_internal(
        &mut self,
        payload: &[u8],
        priority: u8,
        reliability: u8,
        ordering_channel: u8,
        target: SystemAddress,
        now_ms: u32,
    ) -> bool {
        let state = self
            .reliability
            .entry(Self::remote_key(target))
            .or_insert_with(|| RemoteReliability::new(now_ms));
        let outcome = state.send_layer.send(
            (payload.len() * 8) as u32,
            priority,
            reliability,
            ordering_channel,
            payload,
        );
        if !outcome.accepted {
            return false;
        }
        // 源 `ReliabilityLayer::Send` 只入队：`Update` 时从 outgoingPacketBuffer 按权重取消息打包成数据报。
        // 与 send_layer 内部相同的 priority 修正，用于按 `(weight, priority)` 匹配堆项。
        let mut prio = priority;
        if prio > NUMBER_OF_PRIORITIES as u8 || prio as usize >= NUMBER_OF_PRIORITIES {
            prio = HIGH_PRIORITY;
        }
        let is_reliable = matches!(
            outcome.reliability,
            RELIABLE
                | RELIABLE_ORDERED
                | RELIABLE_SEQUENCED
                | RELIABLE_WITH_ACK_RECEIPT
                | RELIABLE_ORDERED_WITH_ACK_RECEIPT
        );
        let ordering_index = outcome.ordering_index.unwrap_or(0);
        let sequencing_index = outcome.sequencing_index.unwrap_or(0);
        for chunk in &outcome.chunks {
            let message_number = if is_reliable {
                let m = state.next_reliable_message_number & 0x00FF_FFFF;
                state.next_reliable_message_number = (m + 1) & 0x00FF_FFFF;
                m
            } else {
                NO_MESSAGE_NUMBER
            };
            let packet = InternalPacket {
                reliability: outcome.reliability,
                data_bit_length: chunk.data_bit_length,
                data: chunk.data.clone(),
                reliable_message_number: message_number,
                ordering_index,
                sequencing_index,
                ordering_channel: outcome.ordering_channel,
                split_packet_count: chunk.split_packet_count,
                split_packet_id: chunk.split_packet_id,
                split_packet_index: chunk.split_packet_index,
            };
            state
                .outgoing
                .entry((chunk.weight, prio))
                .or_default()
                .push_back(packet);
        }
        true
    }

    /// 源 `ReliabilityLayer::Update`（:1770-2140 子集）：按权重从 `outgoingPacketBuffer` 取消息，
    /// 逐条 `WriteToBitStreamFromInternalPacket` 追加到当前数据报；超过 `congestion_mtu`（MTU-28）
    /// 字节时先发送当前数据报；每条可靠消息（含分片）在数据报发出时记录 `PendingReliable`（所在 datagram_number）。
    fn flush_outgoing(&mut self, now_ms: u32) {
        let transport = &self.transport;
        let is_reliable = |rel: u8| {
            matches!(
                rel,
                RELIABLE
                    | RELIABLE_ORDERED
                    | RELIABLE_SEQUENCED
                    | RELIABLE_WITH_ACK_RECEIPT
                    | RELIABLE_ORDERED_WITH_ACK_RECEIPT
            )
        };
        for (key, state) in self.reliability.iter_mut() {
            if state.outgoing.is_empty() {
                continue;
            }
            let target = SystemAddress {
                binary_address: key.0,
                port: key.1,
            };
            let max_bits = (state.send_layer.congestion_mtu() as usize) * 8;
            let mut current: Option<(u32, BitStream, Vec<PendingReliable>)> = None;
            while let Some((weight, priority)) = state.send_layer.heap.pop() {
                let mut pkt_opt = None;
                let mut empty = false;
                if let Some(queue) = state.outgoing.get_mut(&(weight, priority)) {
                    pkt_opt = queue.pop_front();
                    empty = queue.is_empty();
                }
                if empty {
                    state.outgoing.remove(&(weight, priority));
                }
                let Some(pkt) = pkt_opt else {
                    continue;
                };
                // 试写以测量该消息占用的位数（用于打包预算）
                let mut tmp = BitStream::new();
                let packet_bits = write_to_bit_stream(&pkt, &mut tmp);
                if let Some((dn, bs, pend)) = current.take() {
                    if bs.number_of_bits_used() + packet_bits > max_bits {
                        if let Some(t) = transport {
                            let _ = t.send_to(bs.data(), target);
                        }
                        state.pending.extend(pend);
                    } else {
                        current = Some((dn, bs, pend));
                    }
                }
                if current.is_none() {
                    let dn = state.next_datagram();
                    let mut bs = BitStream::new();
                    DatagramHeaderFormat {
                        datagram_number: dn,
                        ..Default::default()
                    }
                    .serialize(&mut bs);
                    current = Some((dn, bs, Vec::new()));
                }
                let (dn, bs, pend) = current.as_mut().expect("datagram");
                write_to_bit_stream(&pkt, bs);
                if is_reliable(pkt.reliability) {
                    pend.push(PendingReliable {
                        datagram_number: *dn,
                        message_number: pkt.reliable_message_number,
                        ordering_index: pkt.ordering_index,
                        sequencing_index: pkt.sequencing_index,
                        payload: pkt.data.clone(),
                        data_bit_length: pkt.data_bit_length,
                        reliability: pkt.reliability,
                        ordering_channel: pkt.ordering_channel,
                        split_packet_count: pkt.split_packet_count,
                        split_packet_id: pkt.split_packet_id,
                        split_packet_index: pkt.split_packet_index,
                        target,
                        sent_at: now_ms,
                    });
                }
            }
            if let Some((_dn, bs, pend)) = current.take() {
                if let Some(t) = transport {
                    let _ = t.send_to(bs.data(), target);
                }
                state.pending.extend(pend);
            }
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
            self.handle_connected_datagram(data, sender, now_ms);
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

    /// 源 `ProcessNetworkPacket` → `ReliabilityLayer::HandleSocketReceiveFromConnectedPlayer` →
    /// `ReliabilityLayer::Receive` → 回调 `ProcessNetworkPacket` 的内部消息循环（per-remote 状态）：
    /// 解析 `DatagramHeaderFormat`；ACK 按 range 移除该 remote 的 pending；NAK 立即重发（复用原 datagram_number）；
    /// 数据报回 ACK（`SendAcksState`）；循环 `CreateInternalPacketFromBitStream` → 去重窗口 → 有序/分片 → 分发。
    fn handle_connected_datagram(&mut self, data: &[u8], sender: SystemAddress, now_ms: u32) {
        let mut bs = BitStream::from_data(data);
        let Some(dhf) = DatagramHeaderFormat::deserialize(&mut bs) else {
            return;
        };
        if !dhf.is_valid {
            return;
        }
        {
            let transport = &self.transport;
            let state = self
                .reliability
                .entry(Self::remote_key(sender))
                .or_insert_with(|| RemoteReliability::new(now_ms));
            // 源 HandleSocketReceiveFromConnectedPlayer :644：timeLastDatagramArrived=RakNet::GetTimeMS()
            state.time_last_datagram_arrived = now_ms;
            if dhf.is_ack {
                let mut ranges = RangeList::default();
                if ranges.deserialize(&mut bs) {
                    for &(min, max) in &ranges.ranges {
                        let mut dn = min;
                        loop {
                            state.pending.retain(|p| p.datagram_number != dn);
                            if dn == max {
                                break;
                            }
                            dn = (dn + 1) & 0x00FF_FFFF;
                        }
                    }
                }
                return;
            }
            if dhf.is_nak {
                let mut ranges = RangeList::default();
                if ranges.deserialize(&mut bs) {
                    Self::resend_nak_ranges(state, transport, &ranges, now_ms);
                }
                return;
            }
            // 源 HandleSocketReceiveFromConnectedPlayer（:842-870）：congestionManager.OnGotPacket →
            // skipped → NAKs.Insert(dn - off)（经 ack_state.on_got_datagram，PORT-NET-029）；
            // OnGotPacket 失败（None）→ 丢弃该数据报（源 return true）。
            let length = data.len() as u32;
            let Some(_skipped) = state.ack_state.on_got_datagram(
                dhf.datagram_number,
                dhf.is_continuous_send,
                dhf.is_packet_pair,
                dhf.needs_b_and_as,
                now_ms as u64,
                length,
            ) else {
                return;
            };
            // 源 Update（:1694-1714）：SendACKs（按 ShouldSendACKs 时机）+ NAKs.Size()>0 → 发一帧 NAK；
            // 本卡在数据报到达时立即发送。
            let frames = state.ack_state.send_acks(now_ms as u64);
            for frame in &frames {
                if let Some(t) = transport {
                    let _ = t.send_to(frame, sender);
                }
            }
            if let Some(nak) = state.ack_state.send_naks() {
                if let Some(t) = transport {
                    let _ = t.send_to(&nak, sender);
                }
            }
        }
        while let Some(packet) = create_internal_packet_from_bit_stream(&mut bs) {
            self.deliver_internal_packet(packet, sender, now_ms);
        }
    }

    /// 源 `HandleSocketReceiveFromConnectedPlayer` 的可靠/有序/分片接收状态（per-remote）：
    /// 分片（`split_packet_count > 0`）：窗口去重后 `SplitPacketReassembler::insert_packet` →
    /// `build_packet` 完整则重组包进入有序/分发；非分片：窗口去重 → 有序/排序 → 分发。
    fn deliver_internal_packet(
        &mut self,
        packet: InternalPacket,
        sender: SystemAddress,
        now_ms: u32,
    ) {
        let payloads: Vec<Vec<u8>> = {
            let state = self.remote_state_mut(sender, now_ms);
            let processed = if packet.split_packet_count > 0 {
                let result = state.window.process_packet(
                    packet.reliability,
                    packet.ordering_channel,
                    packet.reliable_message_number,
                );
                if result != ReceiveWindowResult::Accepted {
                    return;
                }
                let id = packet.split_packet_id;
                state.reassembler.insert_packet(packet, now_ms as u64);
                state.reassembler.build_packet(id, now_ms as u64)
            } else {
                let result = state.window.process_packet(
                    packet.reliability,
                    packet.ordering_channel,
                    packet.reliable_message_number,
                );
                if result != ReceiveWindowResult::Accepted {
                    return;
                }
                Some(packet)
            };
            let mut out = Vec::new();
            if let Some(full) = processed {
                let action = state.ordered_rx.process(full.clone());
                match action {
                    OrderedReceiveAction::NotHandled => out.push(full.data),
                    _ => out.extend(state.ordered_rx.take_output().into_iter().map(|p| p.data)),
                }
            }
            out
        };
        for payload in payloads {
            self.dispatch_payload(&payload, sender, now_ms);
        }
    }

    /// 源 `ProcessNetworkPacket` 中对可靠性层输出包的判定（连接流程消息按 remote connectMode 分派；
    /// 已连接时其它 payload 作为用户数据投递给 producer）。
    fn dispatch_payload(&mut self, payload: &[u8], sender: SystemAddress, now_ms: u32) {
        let Some(&first) = payload.first() else {
            return;
        };
        let addr = PeerAddress::new(sender.binary_address, sender.port, SYSTEM_INDEX_NONE);
        let index = self
            .peer
            .get_remote_system_from_system_address(addr, true, true);
        let mode = index
            .map(|i| self.peer.remote_systems[i].connect_mode)
            .unwrap_or(ConnectMode::NoAction);
        match first {
            message_id::ID_CONNECTION_REQUEST if mode == ConnectMode::UnverifiedSender => {
                self.handle_connection_request(payload, sender, now_ms);
            }
            message_id::ID_CONNECTION_REQUEST_ACCEPTED
                if mode == ConnectMode::RequestedConnection =>
            {
                self.handle_connection_accepted(payload, sender, now_ms);
            }
            message_id::ID_NEW_INCOMING_CONNECTION
                if mode == ConnectMode::HandlingConnectionRequest =>
            {
                self.handle_new_incoming_connection(payload, sender);
            }
            // 源 ProcessNetworkPacket :5556-5573：ID_CONNECTED_PING（byteSize == 1+8）→ 回
            // ID_CONNECTED_PONG + sendPingTime + GetTime()（SendImmediate IMMEDIATE_PRIORITY, UNRELIABLE）；
            // 不投递给用户。
            message_id::ID_CONNECTED_PING => {
                if mode == ConnectMode::Connected && payload.len() == 1 + 8 {
                    let mut bs = BitStream::from_data(&payload[1..]);
                    if let Some(send_ping_time) = bs.read_u64() {
                        let mut out = BitStream::new();
                        out.write_u8(message_id::ID_CONNECTED_PONG);
                        out.write_u64(send_ping_time);
                        out.write_u64(now_ms as u64);
                        let reply = out.data().to_vec();
                        let _ = self.send_internal(&reply, 0, UNRELIABLE, 0, sender, now_ms);
                    }
                }
            }
            // 源 :5539-5555：ID_CONNECTED_PONG（byteSize == 1+8+8）→ 读 sendPingTime/sendPongTime →
            // OnConnectedPong（更新 PingTracker）；不投递给用户（源 rakFree_Ex）。
            message_id::ID_CONNECTED_PONG => {
                if mode == ConnectMode::Connected && payload.len() == 1 + 8 + 8 {
                    let mut bs = BitStream::from_data(&payload[1..]);
                    if let (Some(send_ping_time), Some(send_pong_time)) =
                        (bs.read_u64(), bs.read_u64())
                    {
                        let state = self.remote_state_mut(sender, now_ms);
                        state.pings.on_connected_pong(
                            send_ping_time,
                            send_pong_time,
                            now_ms as u64,
                        );
                    }
                }
            }
            _ if mode == ConnectMode::Connected => {
                let guid = index
                    .map(|i| self.peer.remote_systems[i].guid.g)
                    .unwrap_or(0);
                self.producer.push_back(PeerEvent {
                    data: payload.to_vec(),
                    guid,
                    system_address: sender,
                });
            }
            _ => {}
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
        let payload = bs.data().to_vec();
        // 源 Reply2 分支：SendImmediate(IMMEDIATE_PRIORITY, RELIABLE, 0)（:4617）
        let _ = self.send_internal(&payload, 0, RELIABLE, 0, sender, now_ms);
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
        // 源 OnConnectionRequest：SendImmediate(IMMEDIATE_PRIORITY, RELIABLE_ORDERED, 0)（:3201）
        let reply = result.reply.clone();
        let _ = self.send_internal(&reply, 0, RELIABLE_ORDERED, 0, sender, now_ms);
    }

    fn handle_connection_accepted(&mut self, data: &[u8], sender: SystemAddress, now_ms: u32) {
        let addr = PeerAddress::new(sender.binary_address, sender.port, SYSTEM_INDEX_NONE);
        let index = self
            .peer
            .get_remote_system_from_system_address(addr, true, true);
        let mode = index
            .map(|i| self.peer.remote_systems[i].connect_mode)
            .unwrap_or(ConnectMode::NoAction);
        let ip_list = self.local_ip_list;
        let result = {
            let state = self.remote_state_mut(sender, now_ms);
            handle_connection_request_accepted(
                data,
                mode,
                false,
                sender,
                &ip_list,
                now_ms as u64,
                &mut state.pings,
            )
        };
        let Some(result) = result else {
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
        // 源 CONNECTION_REQUEST_ACCEPTED 分支：NEW_INCOMING_CONNECTION 为 RELIABLE_ORDERED（:5680），
        // PingInternal 为 UNRELIABLE（:3728-3741）
        let resp = result.new_incoming_connection.clone();
        let _ = self.send_internal(&resp, 0, RELIABLE_ORDERED, 0, sender, now_ms);
        if let Some(ping) = &result.ping_packet {
            let ping = ping.clone();
            let _ = self.send_internal(&ping, 0, UNRELIABLE, 0, sender, now_ms);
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

    /// 源 `RakPeer::Send`：经可靠性层封装为 datagram 发送给目标 remote（`Guid(guid)` 或 `Unassigned + broadcast`）。
    fn send(
        &mut self,
        data: &[u8],
        priority: PacketPriority,
        reliability: PacketReliability,
        ordering_channel: u8,
        target: SendTarget,
        broadcast: bool,
    ) -> bool {
        let mut targets: Vec<SystemAddress> = Vec::new();
        match target {
            SendTarget::Guid(g) => {
                if broadcast {
                    // 源 `RakPeer::Send` 的 `RakNetGUID + broadcast=true` 重载：广播给所有已连接 remote，
                    // 排除 guid（ServerSideNetworkHandler::redistributePacket 的排除语义）。
                    for rs in &self.peer.remote_systems {
                        if rs.is_active
                            && rs.connect_mode == ConnectMode::Connected
                            && rs.guid.g != g
                        {
                            targets.push(SystemAddress {
                                binary_address: rs.system_address.binary_address,
                                port: rs.system_address.port,
                            });
                        }
                    }
                } else if let Some(i) = self
                    .peer
                    .get_index_from_guid(PeerGuid::new(g, SYSTEM_INDEX_NONE))
                {
                    let rs = &self.peer.remote_systems[i];
                    if rs.is_active && rs.connect_mode == ConnectMode::Connected {
                        targets.push(SystemAddress {
                            binary_address: rs.system_address.binary_address,
                            port: rs.system_address.port,
                        });
                    }
                }
            }
            SendTarget::Unassigned => {
                if broadcast {
                    for rs in &self.peer.remote_systems {
                        if rs.is_active && rs.connect_mode == ConnectMode::Connected {
                            targets.push(SystemAddress {
                                binary_address: rs.system_address.binary_address,
                                port: rs.system_address.port,
                            });
                        }
                    }
                }
            }
        }
        if targets.is_empty() {
            return false;
        }
        let rel = reliability as u8;
        let mut accepted = false;
        for t in targets {
            accepted |=
                self.send_internal(data, priority as u8, rel, ordering_channel, t, self.now_ms);
        }
        accepted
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
        // 源 `RakNetInstance::connect`（RakNetInstance.cpp:93）：`Connect(host, port, NULL, 0, NULL, 0, 12, 500, 0)`
        // → sendConnectionAttemptCount=12、timeBetweenSendConnectionAttemptsMS=500（PORT-NET-124 修正原 6×1000）。
        self.requested.push(RequestedConnectionAttempt::new_connect(
            target,
            12,
            500,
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

#[cfg(test)]
mod nak_tests {
    use super::*;
    use crate::raknet::datagram::serialize_nak;
    use std::time::Duration;

    /// 收到 NAK 后立即重发 pending，并复用原 datagram_number（不经 500ms 超时）。
    #[test]
    fn received_nak_resends_pending_with_original_datagram_number() {
        let mut peer = UdpRakPeer::new(1);
        assert!(peer.startup(4, 0));
        let peer_port = peer.local_port().expect("peer port");
        let rx = UdpTransport::bind(0).expect("rx");
        let rx_port = rx.local_port().expect("rx port");
        let target = SystemAddress {
            binary_address: 0x0100_007F,
            port: rx_port,
        };
        let payload = vec![129u8, 1, 2, 3];
        let key = (0x0100_007Fu32, rx_port);
        peer.reliability
            .entry(key)
            .or_insert_with(|| RemoteReliability::new(0))
            .pending
            .push(PendingReliable {
                datagram_number: 7,
                message_number: 3,
                ordering_index: 0,
                sequencing_index: 0,
                payload: payload.clone(),
                data_bit_length: 32,
                reliability: RELIABLE,
                ordering_channel: 0,
                split_packet_count: 0,
                split_packet_id: 0,
                split_packet_index: 0,
                target,
                sent_at: 1000,
            });
        // 由对端（rx，即 pending 的 target / per-remote key）发送 NAK（覆盖 datagram 7）
        let mut ranges = RangeList::default();
        ranges.insert(7);
        let (nak, _bits) = serialize_nak(&mut ranges, 1200 * 8);
        let peer_addr = SystemAddress {
            binary_address: 0x0100_007F,
            port: peer_port,
        };
        rx.send_to(&nak, peer_addr).expect("send nak");

        let mut buf = [0u8; 2048];
        let mut received: Option<usize> = None;
        for _ in 0..200 {
            // now=1000，pending.sent_at=1000 → 不触发超时重发；只由 NAK 触发。
            peer.update(1000);
            if let Some((len, _sender)) = rx.recv_from(&mut buf).expect("recv") {
                received = Some(len);
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        let len = received.expect("resend datagram");
        let mut bs = BitStream::from_data(&buf[..len]);
        let dhf = DatagramHeaderFormat::deserialize(&mut bs).expect("dhf");
        assert!(!dhf.is_nak && !dhf.is_ack, "resend must be a data datagram");
        assert_eq!(dhf.datagram_number, 7, "original datagram number reused");
        let pkt = create_internal_packet_from_bit_stream(&mut bs).expect("internal packet");
        assert_eq!(pkt.reliable_message_number, 3);
        assert_eq!(pkt.reliability, RELIABLE);
        assert_eq!(pkt.data, payload);
        // pending 保留（未 ACK），sent_at 被刷新为处理 NAK 时的 now
        let state = peer.reliability.get(&key).expect("remote state");
        assert_eq!(state.pending.len(), 1);
        assert_eq!(state.pending[0].sent_at, 1000);
    }

    #[test]
    fn nak_for_unknown_datagram_resends_nothing() {
        let mut peer = UdpRakPeer::new(1);
        assert!(peer.startup(4, 0));
        let mut ranges = RangeList::default();
        ranges.insert(99);
        let key = (0x0100_007Fu32, 1u16);
        let state = peer
            .reliability
            .entry(key)
            .or_insert_with(|| RemoteReliability::new(0));
        UdpRakPeer::resend_nak_ranges(state, &peer.transport, &ranges, 1000);
        assert!(peer.reliability[&key].pending.is_empty());
    }
    /// 收到数据报序号缺口（0、2、3 → 缺 1）→ 回 ACK 帧与 NAK 帧（覆盖 1）。
    #[test]
    fn skipped_datagram_numbers_generate_nak_frame() {
        let mut peer = UdpRakPeer::new(1);
        assert!(peer.startup(4, 0));
        let peer_port = peer.local_port().expect("peer port");
        let rx = UdpTransport::bind(0).expect("rx");
        let peer_addr = SystemAddress {
            binary_address: 0x0100_007F,
            port: peer_port,
        };
        let raw_datagram = |dn: u32| {
            let mut bs = BitStream::new();
            DatagramHeaderFormat {
                datagram_number: dn,
                ..Default::default()
            }
            .serialize(&mut bs);
            bs.data().to_vec()
        };
        for dn in [0u32, 2, 3] {
            rx.send_to(&raw_datagram(dn), peer_addr).expect("send raw");
        }
        let mut buf = [0u8; 2048];
        let mut nak_ranges: Vec<(u32, u32)> = Vec::new();
        let mut ack_seen = false;
        for _ in 0..300 {
            peer.update(5000);
            while let Ok(Some((len, _sender))) = rx.recv_from(&mut buf) {
                if let Some((h, ranges)) = crate::raknet::datagram::parse_nak(&buf[..len]) {
                    assert!(h.is_nak);
                    nak_ranges.extend(ranges.ranges);
                } else if let Some((h, _r)) = crate::raknet::datagram::parse_ack(&buf[..len]) {
                    if h.is_ack {
                        ack_seen = true;
                    }
                }
            }
            if ack_seen && !nak_ranges.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(ack_seen, "ACK frame expected after receiving datagrams");
        assert!(
            nak_ranges.iter().any(|&(min, max)| min <= 1 && max >= 1),
            "NAK must cover skipped datagram 1: {nak_ranges:?}"
        );
    }
}

#[cfg(test)]
mod remote_health_tests {
    use super::*;
    use crate::raknet::connection_state::RemoteSystem;
    use std::time::Duration;

    fn send_raw_datagram(
        rx: &UdpTransport,
        target: SystemAddress,
        dn: u32,
        reliability: u8,
        payload: &[u8],
    ) {
        let mut bs = BitStream::new();
        DatagramHeaderFormat {
            datagram_number: dn,
            ..Default::default()
        }
        .serialize(&mut bs);
        let packet = InternalPacket {
            reliability,
            data_bit_length: (payload.len() * 8) as u32,
            data: payload.to_vec(),
            ..Default::default()
        };
        write_to_bit_stream(&packet, &mut bs);
        rx.send_to(bs.data(), target).expect("send datagram");
    }

    /// 源 ProcessNetworkPacket :5556-5573：CONNECTED 收到 ID_CONNECTED_PING（byteSize==9）→
    /// 回 ID_CONNECTED_PONG + sendPingTime + GetTime()（UNRELIABLE）。
    #[test]
    fn connected_ping_gets_pong_reply() {
        let rx = UdpTransport::bind(0).expect("rx");
        let rx_port = rx.local_port().expect("port");
        let mut peer = connected_peer_with_remote(rx_port, 1000);
        peer.peer.remote_systems[0].next_ping_time = u64::MAX; // 只测 PONG 回应，不发调度 ping
        let peer_port = peer.local_port().expect("peer port");
        let peer_addr = SystemAddress {
            binary_address: 0x0100_007F,
            port: peer_port,
        };
        let mut payload = vec![message_id::ID_CONNECTED_PING];
        payload.extend_from_slice(&1000u64.to_be_bytes());
        send_raw_datagram(&rx, peer_addr, 0, UNRELIABLE, &payload);

        let mut buf = [0u8; 2048];
        let mut saw_pong: Option<(u64, u64)> = None;
        for _ in 0..200 {
            peer.update(5000);
            while let Ok(Some((len, _s))) = rx.recv_from(&mut buf) {
                let mut bs = BitStream::from_data(&buf[..len]);
                let Some(dhf) = DatagramHeaderFormat::deserialize(&mut bs) else {
                    continue;
                };
                if dhf.is_ack || dhf.is_nak {
                    continue;
                }
                if let Some(pkt) = create_internal_packet_from_bit_stream(&mut bs) {
                    if pkt.data.first() == Some(&message_id::ID_CONNECTED_PONG)
                        && pkt.data.len() == 17
                    {
                        let mut ps = BitStream::from_data(&pkt.data[1..]);
                        saw_pong = Some((ps.read_u64().unwrap_or(0), ps.read_u64().unwrap_or(0)));
                    }
                }
            }
            if saw_pong.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            saw_pong,
            Some((1000, 5000)),
            "pong must echo sendPingTime and now"
        );
        assert!(
            peer.receive().is_none(),
            "CONNECTED_PING/PONG never reach producer"
        );
    }

    /// 源 :5539-5555：CONNECTED 收到 ID_CONNECTED_PONG（byteSize==17）→ OnConnectedPong 更新
    /// PingTracker，不投递给用户。
    #[test]
    fn connected_pong_updates_ping_tracker() {
        let rx = UdpTransport::bind(0).expect("rx");
        let rx_port = rx.local_port().expect("port");
        let mut peer = connected_peer_with_remote(rx_port, 1000);
        peer.peer.remote_systems[0].last_reliable_send = 4000;
        peer.peer.remote_systems[0].next_ping_time = u64::MAX;
        let peer_port = peer.local_port().expect("peer port");
        let peer_addr = SystemAddress {
            binary_address: 0x0100_007F,
            port: peer_port,
        };
        let mut payload = vec![message_id::ID_CONNECTED_PONG];
        payload.extend_from_slice(&1000u64.to_be_bytes());
        payload.extend_from_slice(&2000u64.to_be_bytes());
        send_raw_datagram(&rx, peer_addr, 0, UNRELIABLE, &payload);

        let mut buf = [0u8; 2048];
        let key = (0x0100_007Fu32, rx_port);
        let mut updated = false;
        for _ in 0..200 {
            peer.update(3000);
            let _ = rx.recv_from(&mut buf);
            if let Some(state) = peer.reliability.get(&key) {
                if state.pings.write_index == 1 {
                    updated = true;
                    assert_eq!(state.pings.lowest_ping, 2000); // ping = 3000-1000
                    assert_eq!(state.pings.entries[0].ping_time, 2000);
                    assert_eq!(state.pings.entries[0].clock_differential, 0);
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(updated, "OnConnectedPong should update PingTracker");
        assert!(
            peer.receive().is_none(),
            "CONNECTED_PONG never reaches producer"
        );
    }

    fn connected_peer_with_remote(rx_port: u16, connection_time: u64) -> UdpRakPeer {
        let mut peer = UdpRakPeer::new(1);
        assert!(peer.startup(4, 0));
        peer.peer.remote_systems[0] = RemoteSystem {
            system_address: PeerAddress::new(0x0100_007F, rx_port, SYSTEM_INDEX_NONE),
            guid: PeerGuid::new(555, SYSTEM_INDEX_NONE),
            is_active: true,
            connect_mode: ConnectMode::Connected,
            connection_time,
            mtu_size: 576,
            last_reliable_send: connection_time,
            next_ping_time: 0,
        };
        peer
    }

    /// 源 RunUpdateCycle :5343-5355 心跳：CONNECTED 且距 lastReliableSend > timeoutTime/2（5000）且
    /// 无未确认可靠消息 → PingInternal(RELIABLE)；:5410-5417 调度：CONNECTED 且 time > nextPingTime 且
    /// lowestPing==65535 → 5000ms 后下次 + PingInternal(UNRELIABLE)。
    #[test]
    fn connected_remote_gets_reliable_heartbeat_ping_and_scheduled_ping() {
        let rx = UdpTransport::bind(0).expect("rx");
        let rx_port = rx.local_port().expect("port");
        let mut peer = connected_peer_with_remote(rx_port, 1000);
        let mut buf = [0u8; 2048];
        let mut reliable_ping_seen = false;
        let mut unreliable_ping_seen = false;
        for _ in 0..50 {
            peer.update(6002);
            while let Ok(Some((len, _s))) = rx.recv_from(&mut buf) {
                let mut bs = BitStream::from_data(&buf[..len]);
                if DatagramHeaderFormat::deserialize(&mut bs).is_none() {
                    continue;
                }
                while let Some(pkt) = create_internal_packet_from_bit_stream(&mut bs) {
                    if pkt.data.first() == Some(&message_id::ID_CONNECTED_PING) {
                        if pkt.reliability == RELIABLE {
                            reliable_ping_seen = true;
                        }
                        if pkt.reliability == UNRELIABLE {
                            unreliable_ping_seen = true;
                        }
                    }
                }
            }
            if reliable_ping_seen && unreliable_ping_seen {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(reliable_ping_seen, "heartbeat reliable ping expected");
        assert!(unreliable_ping_seen, "scheduled unreliable ping expected");
        assert_eq!(peer.peer.remote_systems[0].last_reliable_send, 6002);
        assert_eq!(peer.peer.remote_systems[0].next_ping_time, 11002);
    }

    /// 源 RunUpdateCycle :5360-5407 失败检查：REQUESTED_CONNECTION 且 connectionTime 超过 10000ms 未完成 →
    /// 投递 ID_CONNECTION_ATTEMPT_FAILED（:5384-5385）并关闭连接（简化 CloseConnectionInternal 清槽位）。
    #[test]
    fn handshake_timeout_emits_attempt_failed_and_frees_slot() {
        let mut peer = UdpRakPeer::new(1);
        assert!(peer.startup(4, 0));
        peer.peer.remote_systems[0] = RemoteSystem {
            system_address: PeerAddress::new(0x0100_007F, 9999, SYSTEM_INDEX_NONE),
            guid: PeerGuid::new(555, SYSTEM_INDEX_NONE),
            is_active: true,
            connect_mode: ConnectMode::RequestedConnection,
            connection_time: 1000,
            mtu_size: 576,
            last_reliable_send: 1000,
            next_ping_time: 0,
        };
        peer.update(11001); // 11001 - 1000 = 10001 > 10000
        let ev = peer.receive().expect("timeout event");
        assert_eq!(ev.data, vec![message_id::ID_CONNECTION_ATTEMPT_FAILED]);
        assert_eq!(ev.guid, 555);
        assert!(!peer.peer.remote_systems[0].is_active);
        assert_eq!(
            peer.peer.remote_systems[0].connect_mode,
            ConnectMode::NoAction
        );
        assert!(peer.receive().is_none());
    }

    fn pending_entry(datagram_number: u32, target: SystemAddress, sent_at: u32) -> PendingReliable {
        PendingReliable {
            datagram_number,
            message_number: 0,
            ordering_index: 0,
            sequencing_index: 0,
            payload: vec![129u8, 1],
            data_bit_length: 16,
            reliability: RELIABLE,
            ordering_channel: 0,
            split_packet_count: 0,
            split_packet_id: 0,
            split_packet_index: 0,
            target,
            sent_at,
        }
    }

    /// 源 ReliabilityLayer::IsDeadConnection / Update :1679-1692：pending 非空且 AckTimeout →
    /// RunUpdateCycle 失败分支 → ID_CONNECTION_LOST（:5386-5387）并关闭连接。
    #[test]
    fn ack_timeout_dead_connection_emits_connection_lost_and_frees_slot() {
        let rx = UdpTransport::bind(0).expect("rx");
        let rx_port = rx.local_port().expect("port");
        let mut peer = connected_peer_with_remote(rx_port, 1000);
        peer.peer.remote_systems[0].last_reliable_send = u64::MAX;
        peer.peer.remote_systems[0].next_ping_time = u64::MAX;
        let target = SystemAddress {
            binary_address: 0x0100_007F,
            port: rx_port,
        };
        let key = (0x0100_007Fu32, rx_port);
        let st = peer
            .reliability
            .entry(key)
            .or_insert_with(|| RemoteReliability::new(1000));
        st.time_last_datagram_arrived = 1000;
        st.pending.push(pending_entry(1, target, 1000));
        // 12000 - 1000 = 11000 > timeoutTime 10000 且 last-cur 回绕差值 > 10000 → AckTimeout
        peer.update(12000);
        let ev = peer.receive().expect("connection lost event");
        assert_eq!(ev.data, vec![message_id::ID_CONNECTION_LOST]);
        assert_eq!(ev.guid, 555);
        assert!(!peer.peer.remote_systems[0].is_active);
        assert!(
            !peer.reliability.contains_key(&key),
            "state removed on close"
        );
    }

    /// AckTimeout 需 messagesInResendBuffer != 0：pending 为空则不死连接。
    #[test]
    fn ack_timeout_requires_pending_messages() {
        let rx = UdpTransport::bind(0).expect("rx");
        let rx_port = rx.local_port().expect("port");
        let mut peer = connected_peer_with_remote(rx_port, 1000);
        peer.peer.remote_systems[0].last_reliable_send = u64::MAX;
        peer.peer.remote_systems[0].next_ping_time = u64::MAX;
        let key = (0x0100_007Fu32, rx_port);
        peer.reliability
            .entry(key)
            .or_insert_with(|| RemoteReliability::new(1000))
            .time_last_datagram_arrived = 1000;
        peer.update(12000);
        assert!(peer.receive().is_none());
        assert!(peer.peer.remote_systems[0].is_active);
    }

    /// 最近收到数据报则 AckTimeout 不成立（curTime - timeLastDatagramArrived <= timeoutTime）。
    #[test]
    fn recent_datagram_prevents_ack_timeout() {
        let rx = UdpTransport::bind(0).expect("rx");
        let rx_port = rx.local_port().expect("port");
        let mut peer = connected_peer_with_remote(rx_port, 1000);
        peer.peer.remote_systems[0].last_reliable_send = u64::MAX;
        peer.peer.remote_systems[0].next_ping_time = u64::MAX;
        let target = SystemAddress {
            binary_address: 0x0100_007F,
            port: rx_port,
        };
        let key = (0x0100_007Fu32, rx_port);
        let st = peer
            .reliability
            .entry(key)
            .or_insert_with(|| RemoteReliability::new(1000));
        st.time_last_datagram_arrived = 11000;
        st.pending.push(pending_entry(1, target, 11000));
        peer.update(12000); // 12000 - 11000 = 1000 < timeoutTime
        assert!(peer.receive().is_none());
        assert!(peer.peer.remote_systems[0].is_active);
    }
}

#[cfg(test)]
mod packing_tests {
    use super::*;
    use crate::raknet::connection_state::RemoteSystem;
    use std::time::Duration;

    /// 源 `ReliabilityLayer::Update`（:1770-2140 子集）：多条小消息在 `outgoingPacketBuffer` 中按权重取出，
    /// 追加进同一 datagram（≤ congestion_mtu 字节）；超出预算时先发送当前数据报。
    #[test]
    fn multiple_small_messages_share_one_datagram() {
        let rx = UdpTransport::bind(0).expect("rx");
        let rx_port = rx.local_port().expect("port");
        let mut peer = UdpRakPeer::new(1);
        assert!(peer.startup(4, 0));
        peer.peer.remote_systems[0] = RemoteSystem {
            system_address: PeerAddress::new(0x0100_007F, rx_port, SYSTEM_INDEX_NONE),
            guid: PeerGuid::new(555, SYSTEM_INDEX_NONE),
            is_active: true,
            connect_mode: ConnectMode::Connected,
            connection_time: 1000,
            mtu_size: 576,
            last_reliable_send: u64::MAX,
            next_ping_time: u64::MAX,
        };
        for i in 1..=3u8 {
            assert!(peer.send(
                &[129u8, i],
                PacketPriority::High,
                PacketReliability::ReliableOrdered,
                0,
                SendTarget::Guid(555),
                false
            ));
        }
        let mut buf = [0u8; 2048];
        let mut datagrams: Vec<(u32, Vec<Vec<u8>>)> = Vec::new();
        for _ in 0..200 {
            peer.update(1000);
            while let Ok(Some((len, _s))) = rx.recv_from(&mut buf) {
                let mut bs = BitStream::from_data(&buf[..len]);
                let Some(dhf) = DatagramHeaderFormat::deserialize(&mut bs) else {
                    continue;
                };
                if dhf.is_ack || dhf.is_nak {
                    continue;
                }
                let mut payloads = Vec::new();
                while let Some(pkt) = create_internal_packet_from_bit_stream(&mut bs) {
                    payloads.push(pkt.data);
                }
                datagrams.push((dhf.datagram_number, payloads));
            }
            if datagrams.iter().map(|(_, p)| p.len()).sum::<usize>() == 3 {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            datagrams.len(),
            1,
            "expected one packed datagram: {datagrams:?}"
        );
        assert_eq!(
            datagrams[0].1,
            vec![vec![129u8, 1], vec![129u8, 2], vec![129u8, 3]]
        );
    }

    fn remote_with_guid(port: u16, guid: u64, connection_time: u64) -> RemoteSystem {
        RemoteSystem {
            system_address: PeerAddress::new(0x0100_007F, port, SYSTEM_INDEX_NONE),
            guid: PeerGuid::new(guid, SYSTEM_INDEX_NONE),
            is_active: true,
            connect_mode: ConnectMode::Connected,
            connection_time,
            mtu_size: 576,
            last_reliable_send: u64::MAX,
            next_ping_time: u64::MAX,
        }
    }

    /// 源 `RakPeer::Send(..., RakNetGUID excludeGuid, true)`：广播给所有已连接 remote，排除该 guid。
    /// PORT-NET-103：`ServerSideNetworkHandler::redistributePacket` 依赖此语义。
    #[test]
    fn guid_with_broadcast_excludes_the_guid() {
        let rx_excluded = UdpTransport::bind(0).expect("rx excluded");
        let rx_other = UdpTransport::bind(0).expect("rx other");
        let port_excluded = rx_excluded.local_port().expect("port excluded");
        let port_other = rx_other.local_port().expect("port other");
        let mut peer = UdpRakPeer::new(1);
        assert!(peer.startup(4, 0));
        peer.peer.remote_systems[0] = remote_with_guid(port_excluded, 555, 1000);
        peer.peer.remote_systems[1] = remote_with_guid(port_other, 777, 1000);

        let payload = [129u8, 5, 9];
        assert!(peer.send(
            &payload,
            PacketPriority::High,
            PacketReliability::ReliableOrdered,
            0,
            SendTarget::Guid(555),
            true
        ));

        let has_payload = |rx: &UdpTransport| {
            let mut buf = [0u8; 2048];
            let mut found = false;
            while let Ok(Some((len, _s))) = rx.recv_from(&mut buf) {
                let mut bs = BitStream::from_data(&buf[..len]);
                if DatagramHeaderFormat::deserialize(&mut bs).is_none() {
                    continue;
                }
                while let Some(pkt) = create_internal_packet_from_bit_stream(&mut bs) {
                    if pkt.data == payload {
                        found = true;
                    }
                }
            }
            found
        };

        let mut other_got = false;
        let mut excluded_got = false;
        for _ in 0..200 {
            peer.update(1000);
            other_got |= has_payload(&rx_other);
            excluded_got |= has_payload(&rx_excluded);
            if other_got {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            other_got,
            "the non-excluded remote must receive the broadcast"
        );
        assert!(
            !excluded_got,
            "the excluded guid must not receive the broadcast"
        );
    }

    /// 单播（`broadcast=false`）仍只发给指定 guid。
    #[test]
    fn guid_without_broadcast_sends_only_to_that_guid() {
        let rx_excluded = UdpTransport::bind(0).expect("rx excluded");
        let rx_other = UdpTransport::bind(0).expect("rx other");
        let port_excluded = rx_excluded.local_port().expect("port excluded");
        let port_other = rx_other.local_port().expect("port other");
        let mut peer = UdpRakPeer::new(1);
        assert!(peer.startup(4, 0));
        peer.peer.remote_systems[0] = remote_with_guid(port_excluded, 555, 1000);
        peer.peer.remote_systems[1] = remote_with_guid(port_other, 777, 1000);

        let payload = [129u8, 6, 9];
        assert!(peer.send(
            &payload,
            PacketPriority::High,
            PacketReliability::ReliableOrdered,
            0,
            SendTarget::Guid(555),
            false
        ));

        let has_payload = |rx: &UdpTransport| {
            let mut buf = [0u8; 2048];
            let mut found = false;
            while let Ok(Some((len, _s))) = rx.recv_from(&mut buf) {
                let mut bs = BitStream::from_data(&buf[..len]);
                if DatagramHeaderFormat::deserialize(&mut bs).is_none() {
                    continue;
                }
                while let Some(pkt) = create_internal_packet_from_bit_stream(&mut bs) {
                    if pkt.data == payload {
                        found = true;
                    }
                }
            }
            found
        };

        let mut excluded_got = false;
        let mut other_got = false;
        for _ in 0..200 {
            peer.update(1000);
            excluded_got |= has_payload(&rx_excluded);
            other_got |= has_payload(&rx_other);
            if excluded_got {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(excluded_got, "the targeted guid must receive the unicast");
        assert!(!other_got, "other remotes must not receive the unicast");
    }
}
