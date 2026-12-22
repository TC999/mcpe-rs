---
id: PORT-NET-041
title: "阶段 3 接线：UdpRakPeer 可靠性状态机（消息号/ACK 回执/去重窗口/有序接收/超时重发）与用户数据 send/receive（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
  - crates/mc-net/tests/udp_peer.rs
depends_on: [PORT-NET-020, PORT-NET-021, PORT-NET-022, PORT-NET-028, PORT-NET-040]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 3 接线：给 `UdpRakPeer` 补上最小可靠性状态机，并打通用户数据 `send()` / 接收事件：
可靠消息号分配、ACK 回执（`SendAcksState`）、ACK 到达后移除等待项、`ReceivedPacketWindow` 去重、
`OrderedReceiveState` 有序交付、超时重发、以及 `SendTarget::Guid`/广播的用户数据发送与 producer 投递。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 消息号 | `send_internal` 对 RELIABLE/RELIABLE_SEQUENCED/RELIABLE_ORDERED(+ACK_RECEIPT) | `next_reliable_message_number` 递增（24 位回绕）；UNRELIABLE 用 `NO_MESSAGE_NUMBER`；记录 `PendingReliable`（datagram/message/ordering/sequencing/payload/reliability/channel/target/sent_at） | L1（`write_to_bit_stream`/消息号写入段已 L0 golden） |
| 排序索引 | 发送 RELIABLE_ORDERED/SEQUENCED | `OrderingWriteState::assign(reliability, channel)` 给出 ordering_index / sequencing_index；RELIABLE 无 | L1 |
| ACK 回执 | 收到非 ACK/NAK 数据报 | `SendAcksState::insert_acknowledgement(dh.datagram_number)` → `send_acks(now)` → 回发 ACK 帧 | L1 |
| ACK 处理 | 收到 `is_ack` 数据报 | `RangeList::deserialize`；对 [min,max] 范围 `pending.retain(datagram_number != dn)`；NAK 忽略 | L1 |
| 去重 | 收到内部包 | `ReceivedPacketWindow::process_packet(reliability, channel, reliable_message_number)` ≠ Accepted → 丢弃 | L1 |
| 有序交付 | 收到内部包 | `OrderedReceiveState::process`；NotHandled → 直接投递 payload；否则 `take_output()` 依序投递 | L1 |
| 用户数据投递 | remote `CONNECTED` 且 payload 非握手 id | 投递 `PeerEvent { data, guid: remote.guid, system_address }` | L1 |
| 用户数据发送 | `send(data, priority, reliability, channel, Guid(g), _)` / `Unassigned + broadcast=true` | 经 `send_internal` 发送；无连接目标/未知 guid/非广播 Unassigned → false；成功 → true | L1 |
| 超时重发 | `now - sent_at >= 500ms` 的 pending | 重新封装为新 datagram（新 datagram_number、同 message_number/ordering/sequencing/payload）发送，更新 sent_at | L1（简化，见差异） |
| 集成（loopback） | 两实例 | 完整握手至双端 CONNECTED；client → server 两条 ReliableOrdered + 一条 Reliable 按序收到；server → client 单播与广播均收到 | L1 |

## 3. 源行为笔记

- 消息号：源 `sendReliableMessageNumberIndex`（`IncreaseReliableMessageNumber`，ReliabilityLayer 内部）；
  `WriteToBitStreamFromInternalPacket` 对可靠类写 24 位 `reliableMessageNumber`（:201）。
- ACK 发送：源 `SendAcknowledgementPacket` → `acknowlegements.InsertAck`；`SendACKs`（:2913-3020）在 `ShouldSendACKs` 成立时发送；
  `SendAcksState` 为 PORT-NET-028 的 L0 golden 移植。
- ACK 接收：源 `HandleSocketReceiveFromConnectedPlayer` 的 `incomingAcks.Deserialize`（:679-...）→ 范围循环；
  本卡用 `RangeList::deserialize`（PORT-NET-016）解析。
- 去重/有序：`hasReceivedPacketQueue`/`receivedPacketWindow`（PORT-NET-021）、`OrderedReceiveState`（PORT-NET-022）；
  交付顺序见 `HandleSocketReceiveFromConnectedPlayer` 的 `readyPackets`/`reliabilityLayer.Receive` 循环。
- `RakPeer::Send`：经 `SendImmediate` → `ReliabilityLayer::Send`（本卡简化为直接封装并记录 pending）。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`：
  - 字段新增：`next_reliable_message_number`、`ack_state: SendAcksState`（`new(DEFAULT_MTU_SIZE)`）、
    `window: ReceivedPacketWindow`、`ordered_rx: OrderedReceiveState`、`ordering_write: OrderingWriteState`、
    `pending: Vec<PendingReliable>`；`PendingReliable { datagram_number, message_number, ordering_index, sequencing_index, payload, reliability, ordering_channel, target, sent_at }`；`RESEND_TIMEOUT_MS=500`；
  - `send_internal(payload, reliability, ordering_channel, target, now_ms)`：分配消息号/排序索引 → `DatagramHeaderFormat` + `write_to_bit_stream` → 发送 → reliable 类记录 pending；
  - `handle_connected_datagram`：`is_ack` → RangeList 移除 pending；`is_nak` 忽略；数据报回 ACK；内部包 → `deliver_internal_packet`；
  - `deliver_internal_packet`：窗口去重 → ordered_receive → `dispatch_payload`；
  - `dispatch_payload`：连接流程 id 按 mode 分派；CONNECTED 其它 payload 投递 producer；
  - `update(now)` 增补 pending 超时重发循环；
  - `impl RakPeer::send`：`Guid(g)` 查 remote（active+Connected）→ `send_internal`；`Unassigned+broadcast` → 所有 connected；否则 false。
- 测试：`tests/udp_peer.rs` 追加用户数据段（两条 ReliableOrdered + 一条 Reliable 按序、单播回发、广播、未知 guid / 非广播 Unassigned 返回 false）。
- 差异（登记）：
  - 未接完整 `ReliabilityLayer`（`SendLayerState` 分片/MTU 打包、`ResendList`/`AckReceiveState` 统计、`CongestionControl` 拥塞窗口、
    可靠发送顺序按 `OrderingWriteState` 但无 `OutgoingPacketBuffer` 优先级队列）；
  - NAK 不触发即时重发（等 500ms 超时）；重发重新分配 datagram_number（源按 datagramHistory 发送）；
  - 接收端不校验顺序号/消息号连续性（窗口仅去重）；无序投递直接交给 producer（不排序）；
  - 单连接简化：去重窗口/有序接收状态为 peer 级全局（非每 remote）；多连接会互相影响；
  - 一条消息一个数据报（不分片/不打包多条）；未实现 ack receipt（SND_RECEIPT）机制；
  - `send()` 的 `priority` 参数忽略（无优先级队列）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] loopback 完整握手仍通过（ACCEPTED/NEW_INCOMING 事件 + 双端 CONNECTED）
- [x] 用户数据：client → server 两条 ReliableOrdered + 一条 Reliable 按序到达；server → client 单播 + 广播到达
- [x] 未知 guid / 非广播 Unassigned → send 返回 false
- [x] ACK 回执与 ACK 处理（移除 pending）、去重窗口与有序接收状态接线
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：可靠性状态机最小接线 + 用户数据 send/receive |
| 测试 | `cargo test -p mc-net --test udp_peer` **1/1**（握手 + ping/pong + 用户数据按序/回发/广播）；`mc-net --lib` **153/153** |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-042：接 `SendLayerState`/`OutgoingPacketBuffer` 优先级队列与分片重组（大包），或 `RunUpdateCycle` 主循环与 `RakNetInstance` 接线 |
