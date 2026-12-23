---
id: PORT-NET-042
title: "阶段 3 接线：UdpRakPeer 接入 SendLayerState（修正/分片/优先级）与 SplitPacketReassembler 分片重组（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
  - crates/mc-net/tests/udp_peer.rs
depends_on: [PORT-NET-018, PORT-NET-019, PORT-NET-020, PORT-NET-024, PORT-NET-041]
equivalence: L1
estimate: 1d
---

## 1. 目标

ADR-002 阶段 3 接线：把 `UdpRakPeer` 的发送路径接入 `SendLayerState`（源 `ReliabilityLayer::Send` :1442-1586 组合，
PORT-NET-024），把接收路径接入 `SplitPacketReassembler`（PORT-NET-019），使 >MTU 消息可正确分片/重组。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 发送修正 | `send_internal(payload, priority, reliability, channel, target, now)` | 经 `SendLayerState::send(data_bits, priority, reliability, channel, payload)`：priority/reliability/channel 修正、写索引分配（`OrderingWriteState`）、分片判定（`max_data_size_bytes(congestion_mtu)`，默认 576-28=548 → 516B）与 reliability 升级、heap 权重 | L1（各段 L0 golden 锁定） |
| 发送出队 | 每次 send | `heap.pop()` × chunks.len()（发送即出队，避免堆权重漂移）；统计计数保留累计值（差异） | L1 |
| 分片编码 | 分片（`split_packet_count>0`） | 每片一个 datagram（`split_packet_count/id/index` 写入 `InternalPacket`）；每片独立可靠消息号（源 `Update` :1957 对 packetsToSendThisUpdate 每项分配）；pending 记录分片元数据与 `data_bit_length` 以便重发保真 | L1 |
| 分片接收 | 收到分片内部包 | 先 `ReceivedPacketWindow::process_packet` 去重（每片消息号不同）；`SplitPacketReassembler::insert_packet(packet, now)` → `build_packet(id, now)` 完整时得重组包（`split_packet_count=0`、数据拼接、保留首片的 reliability/ordering/sequencing/message_number） | L1 |
| 重组交付 | 重组完成 | 直接 `deliver_ordered(full)`（不再经窗口，避免首片消息号重复）；非分片仍：窗口 → ordered → dispatch | L1 |
| `send()` priority | `PacketPriority` 枚举值 | `priority as u8` 传入 `SendLayerState::send`；数据为空/未被接受 → 返回 false | L1 |
| 集成（loopback） | 600 字节 ReliableOrdered（>516 分片）→ 重组完整；随后 500 字节（不分片） | server 依次收到完整 600 字节与 500 字节 payload；握手/ping/pong/回发/广播保持通过 | L1 |

## 3. 源行为笔记

- `ReliabilityLayer::Send`（:1442-1586）：reliability 修正（:1460-1461）、priority 修正（:1463-1464）、
  channel 修正（:1466-1467）、空数据拒绝（:1470-1473）、分片判定 `numberOfBytes > maxDataSize(mtu-28)`（:1507-1509）、
  分片 reliability 升级（:1512-1524）、写索引（:1528-1560）、分片/入队（:1562-1586）。组合见 `send_layer.rs`（PORT-NET-024，L0 golden）。
- 可靠消息号：`ReliabilityLayer::Update` :1957 `internalPacket->reliableMessageNumber=sendReliableMessageNumberIndex;`
  （对 `packetsToSendThisUpdate` 每项，即每分片独立号）；`sendReliableMessageNumberIndex++`（:1985）。
- 分片接收：`HandleSocketReceiveFromConnectedPlayer` 中 splitPacketCount>0 → `InsertIntoSplitPacketList`
  → `BuildPacketFromSplitPacketList`（:2915-3124，见 `split.rs` PORT-NET-019，L0 golden）。
- 默认 MTU：`defaultMTUSize = 576`（RakPeer.cpp:199）；`congestion_mtu = MTUSize - 28 = 548`（Reset :349）；
  `maxDataSize`：548 - 9 - 23 = 516 字节。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`：
  - 字段：`ordering_write: OrderingWriteState` → `send_layer: SendLayerState`（`new(DEFAULT_MTU_SIZE)`）；新增 `reassembler: SplitPacketReassembler`；
  - `PendingReliable` 增加 `data_bit_length`、`split_packet_count/id/index`；重发时保真复用；
  - `send_internal` 改经 `send_layer.send` 并返回 bool；对每个 chunk 分配消息号/数据报号、写 datagram 头 + internal packet 并发 pending；
  - `deliver_internal_packet` 分片路径：窗口去重 → `reassembler.insert_packet` → `build_packet` → `deliver_ordered`；
    非分片：窗口 → `deliver_ordered`（`ordered_rx` → `dispatch_payload`）；
  - `send()`：`priority as u8` 传入；返回是否至少一个目标接受。
- 测试：`tests/udp_peer.rs` 追加分片段（600 字节 → 分片重组；500 字节紧随有序到达）。
- 差异（登记）：
  - 仍是一条消息/一片一个 datagram（未接 `Update` 的多消息打包/`DatagramAssembly` 合并）；
  - heap 每次发送后直接 pop，不按权重顺序重排实际发送顺序；`message_in_send_buffer`/`bytes_in_send_buffer` 统计保留累计值（未在发送后扣减）；
  - 分片重组通道超时清理（源 `SplitPacketChannelList` 的 `lastUpdateTime`/清除逻辑）未接；
  - 重组完成后的首片消息号沿用 first part 号；若首片为 index!=0（乱序先到）时 `build_from_channel` 取 `split_packet_list[0]` 元数据，行为与源一致由 split.rs 保证；
  - 接收分片的窗口去重按每片消息号进行（每片独立号）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 600 字节用户数据经分片（默认 MTU 576 → 516 分片阈值）后由重组器完整还原并投递
- [x] 紧随的 500 字节不分片消息按序到达
- [x] 握手/ping/pong/回发/广播/未知目标测试保持通过
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`SendLayerState` + `SplitPacketReassembler` 接线 |
| 测试 | `cargo test -p mc-net --test udp_peer` **1/1**（含 600 字节分片重组）；`mc-net --lib` **153/153** |
| golden | 无新增（`SendLayerState`/`split.rs`/`send_state.rs` 均有 L0 golden）；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-043：NAK 即时重发 + 每 remote 接收状态（多连接）+ `Update` 多消息打包/`DatagramAssembly`，或 `RunUpdateCycle` 主循环 + `RakNetInstance` 接线 |
