---
id: PORT-NET-043
title: "阶段 3 接线：UdpRakPeer 收到 NAK 即时重发（复用原 datagram_number）（M5，L1 单元测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
depends_on: [PORT-NET-027, PORT-NET-029, PORT-NET-042]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：补上 `UdpRakPeer` 的 NAK 接收路径，对 NAK 覆盖的 pending 可靠数据报**立即重发**（不经 500ms 超时），
并复用原 `datagram_number`；同时把超时重发与 NAK 重发的封装统一到 `send_pending_with_datagram_number`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| NAK 解析 | 数据报 `dhf.is_nak==true` | `RangeList::deserialize(&mut bs)` 解析（失败忽略）→ `resend_nak_ranges(&ranges, now)` | L1（`DatagramHeaderFormat`/`RangeList` L0 golden 锁定） |
| NAK 重发 | NAK range 覆盖 `pending` 中 `datagram_number` 的项 | 按 datagram_number 升序逐项用**原 datagram_number**重新封装（同 reliability/message_number/ordering/sequencing/channel/split 元数据/data）发送到原 target；刷新 `sent_at = now`；pending 保留（等待 ACK） | L1 |
| 无匹配 | NAK 范围不含任何 pending | 无发送、无状态变化 | L1 |
| 超时重发 | `now - sent_at >= 500ms` | 仍分配新 datagram_number（与上一卡一致），改用统一封装 helper | L1 |
| 与 ACK 互斥 | ACK 分支不变 | ACK 仍移除 pending 项（按 range）；NAK 不移除 | L1 |

## 3. 源行为笔记

- 源 `ReliabilityLayer::HandleSocketReceiveFromConnectedPlayer` 的 NAK 分支（ReliabilityLayer.cpp:791-870）：
  `else if (dhf.isNAK) { incomingNAKs.Deserialize(...); for 每个 range { 遍历 datagramHistory 找该 datagramNumber 的
  internal packets → Resend(internalPacket, ...) } }`；重发复用原 datagram 的 `datagramNumber` 与消息内容。
- 源超时重发路径（`Update` 的 `resendList`/`nextActionTime`，PORT-NET-025）：本卡维持固定 500ms 的简化实现。
- NAK 的线上格式见 `datagram.rs::serialize_nak`/`parse_nak`（PORT-NET-016/029，L0 golden）。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`：
  - 新增 `send_pending_with_datagram_number(&PendingReliable, datagram_number)`：统一的重发封装（`DatagramHeaderFormat` +
    `write_to_bit_stream(InternalPacket)`）；
  - `update` 的超时重发循环改调该 helper（新 datagram_number 逻辑不变）；
  - 新增 `resend_nak_ranges(&RangeList, now_ms)`：对每个 range 收集 pending 中 `min<=dn<=max` 的索引、按 datagram_number
    升序重发并刷新 sent_at（只遍历 pending 项，避免源的大范围逐号循环）；
  - `handle_connected_datagram` 的 `is_nak` 分支：RangeList 反序列化 → `resend_nak_ranges`。
- 测试（模块内 `#[cfg(test)] mod nak_tests`）：
  - `received_nak_resends_pending_with_original_datagram_number`：`UdpTransport` 收端 + 第三方 socket 发 `serialize_nak`；
    `peer.update(1000)` 处理 NAK → 收端收到数据报，断言 `datagram_number == 7`（原号）、`is_nak/is_ack == false`、
    internal packet 的 message_number/reliability/data 与原 pending 一致、pending 保留且 `sent_at` 刷新；
  - `nak_for_unknown_datagram_resends_nothing`。
- 差异（登记）：
  - 只处理**收到**的 NAK；未实现**生成** NAK（源在 `ReceivedPacketWindow` 检测 holeCount 丢包并回 NAK；
    本卡仍无 per-datagram 序号缺口跟踪）；
  - 源 NAK 通过 `datagramHistory` 找回原 datagram 的所有 internal packets；本卡一条消息/片一个 datagram，按
    `datagram_number` 匹配 `pending`（等价于该 datagram 的唯一消息）；
  - 超时重发仍分配新 datagram_number（源可复用/重排 datagramHistory，未逐项对齐）；
  - NAK 不校验来源地址（与 ACK 相同简化）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] NAK 覆盖 pending → 立即重发，复用原 datagram_number，报文内容与元数据保真
- [x] pending 保留、sent_at 刷新（不因 NAK 被移除）
- [x] 无匹配 NAK 不发送
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：NAK 即时重发接线 |
| 单元 | `mc-net --lib` **155/155**（新增 nak_tests 2） |
| 集成 | `golden` 既有 34 个 golden 二进制全绿；`udp_peer` 集成 1/1 仍通过；verify files=203 |
| 后续 | PORT-NET-044：每 remote 接收/发送状态（多连接）与 NAK 生成（丢包检测），或 `Update` 多消息打包/`DatagramAssembly`，或 `RunUpdateCycle` 主循环 + `RakNetInstance` 接线 |
