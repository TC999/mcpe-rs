---
id: PORT-NET-045
title: "阶段 3 接线：UdpRakPeer 接入 OnGotPacket/NAK 生成（丢包检测）+ NAK 帧发送（M5，L1 单元测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
depends_on: [PORT-NET-016, PORT-NET-017, PORT-NET-029, PORT-NET-043, PORT-NET-044]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：把数据报接收入口从简化的 `insert_acknowledgement(dn)` 换成源 `HandleSocketReceiveFromConnectedPlayer`
的 `congestionManager.OnGotPacket(...) → skipped` 路径（`SendAcksState::on_got_datagram`，PORT-NET-029），
使数据报序号缺口生成 NAK（`NAKs.Insert(dn - off)`），并在数据报到达后发送 ACK 帧与 NAK 帧（源 `Update` :1694-1714）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| OnGotPacket | 数据报（非 ACK/NAK） | `ack_state.on_got_datagram(dn, is_continuous_send, is_packet_pair, needs_b_and_as, time, length)`；返回 `None`（OnGotPacket 失败）→ 丢弃该数据报（源 return true） | L1（`on_got_datagram` 已由 PORT-NET-029 L0 golden 锁定） |
| ACK 登记 | 成功 | 内部 `send_acknowledgement_packet(dn, 0)` 等价原 insert_acknowledgement；随后 `send_acks(now)` 立即发 ACK 帧 | L1 |
| NAK 生成 | `skipped > 0`（如收到 0、2、3 → 缺 1） | `ack_state.send_naks()` → `Some(frame)`（一帧 `DatagramHeaderFormat{isNAK=true} + NAKs.serialize`）发送到 sender；缺口区间覆盖缺失序号 | L1 |
| NAK 无缺口 | `skipped == 0` | `send_naks()` → None，不发送 | L1 |
| 既有回归 | 握手/单播/分片重组/多连接/NAK 重发 | 全部保持通过 | L1 |

## 3. 源行为笔记

- `ReliabilityLayer::HandleSocketReceiveFromConnectedPlayer`（ReliabilityLayer.cpp:842-870）：
  `if (!congestionManager.OnGotPacket(dhf.datagramNumber, dhf.isContinuousSend, timeRead, length, &skippedMessageCount))`
  → 错误并 `return true`；`if (dhf.isPacketPair) OnGotPacketPair(...)`；`remoteSystemNeedsBAndAS = dhf.needsBAndAs`；
  `for (skippedMessageOffset = skippedMessageCount; skippedMessageOffset > 0; skippedMessageOffset--) NAKs.Insert(dhf.datagramNumber - skippedMessageOffset);`；
  `SendAcknowledgementPacket(dhf.datagramNumber, 0)`（`INCLUDE_TIMESTAMP_WITH_DATAGRAMS==0`）。
- `ReliabilityLayer::Update`（:1694-1714）：`if (congestionManager.ShouldSendACKs(time,timeSinceLastTick)) SendACKs(...);`
  `if (NAKs.Size()>0) { dhfNAK{isNAK=true,isACK=false,isPacketPair=false}.Serialize; NAKs.Serialize(GetMaxDatagramSizeExcludingMessageHeaderBits(), true); SendBitStream(...); }`。
- 上述两段已由 `ack.rs::SendAcksState::{on_got_datagram, send_acks, send_naks}` 精确移植（PORT-NET-029，L0 golden）。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`（不改其它模块）：
  - `handle_connected_datagram` 数据报路径：`let length = data.len() as u32; let Some(_skipped) = state.ack_state.on_got_datagram(dn, dhf.is_continuous_send, dhf.is_packet_pair, dhf.needs_b_and_as, now_ms as u64, length) else { return; };`
    → `state.ack_state.send_acks(now_ms as u64)` 逐帧发送 → `state.ack_state.send_naks()` 若 Some 发送给 sender。
- 测试（`udp_peer.rs` 模块内 `nak_tests::skipped_datagram_numbers_generate_nak_frame`）：
  `UdpTransport` 对端发 raw datagram 0、2、3（仅 `DatagramHeaderFormat`）→ `peer.update` 循环 → rx 收到 ACK 帧（`parse_ack` is_ack）
  与 NAK 帧（`parse_nak`），断言 NAK ranges 覆盖 1。
- 差异（登记）：
  - 源的 ACK/NAK 发送时机由 `congestionManager.ShouldSendACKs(time, timeSinceLastTick)` 控制在 `Update` 中批量发送；
    本卡仍在**数据报到达时**立即发 ACK 与 NAK 一帧（与 PORT-NET-041 的简化一致）；
  - 未建模 `OnGotPacketPair` 对 congestion 的额外调用（已调用，但 congestion 的 packet pair 统计仍为简化移植）；
  - 收到数据报中的 `data.len()` 作为 `length` 传给 OnGotPacket（源传入 UDP 负载长度，一致）；
  - 源 `NAKs` 跨多次 Update 累积并只在 Update 发一帧（装不下保留）；本卡同样用 `send_naks` 的一帧语义，但在每次数据报到达时调用。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 数据报接收走 `on_got_datagram`（含 congestion OnGotPacket 与 SendAcknowledgementPacket 等价）
- [x] 序号缺口生成 NAK 并发送（测试：0、2、3 → NAK 覆盖 1；同时有 ACK）
- [x] 既有 udp_peer 集成 2/2 与 lib 测试保持通过
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`on_got_datagram`/NAK 生成接线 |
| 测试 | `mc-net --lib` **156/156**（新增 nak_tests::skipped_datagram_numbers_generate_nak_frame）；`udp_peer` 集成 **2/2** |
| golden | 无新增（`on_got_datagram`/`send_naks` 已在 PORT-NET-029 L0 golden）；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-046：`Update` 多消息打包（`DatagramAssembly`+`send_layer` 堆消费）或 `RunUpdateCycle` 主循环（ping 维护/连接超时清理）+ `RakNetInstance` 接线 |
