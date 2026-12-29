---
id: PORT-NET-044
title: "阶段 3 接线：UdpRakPeer 可靠性层状态 per-remote 化（多连接隔离，M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
  - crates/mc-net/tests/udp_peer.rs
depends_on: [PORT-NET-019, PORT-NET-020, PORT-NET-021, PORT-NET-022, PORT-NET-024, PORT-NET-028, PORT-NET-037, PORT-NET-041, PORT-NET-042, PORT-NET-043]
equivalence: L1
estimate: 1d
---

## 1. 目标

ADR-002 阶段 3：把 `UdpRakPeer` 中全局的可靠性层状态迁入 per-remote `RemoteReliability`（对应源每个
`RemoteSystemStruct` 内嵌的 `reliabilityLayer` 与 `pingAndClockDifferential` 等字段），支持多客户端同时连接且
各连接的去重窗口/有序接收/ACK/分片重组/发送队列/消息号互不干扰。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 状态分桶 | 对端 `SystemAddress` | key = `(binary_address, port)`（`remote_key`）；`remote_state_mut` 首次访问创建 `RemoteReliability::new()` | L1 |
| 发送（per-remote） | `send_internal(payload, priority, reliability, channel, target, now)` | 状态取 `target` 的桶：`send_layer`（写索引/分片/消息号）、`next_datagram_number`、`pending` 均按 remote 独立 | L1 |
| 接收（per-remote） | 数据报/内部包（按 sender 取桶） | ACK 移除该 remote pending；NAK 立即重发该 remote pending；回 ACK 用该 remote `ack_state`；窗口去重、分片重组、有序接收均按 remote | L1 |
| 超时重发 | `update(now)` | 遍历所有 remote 桶的 pending，超时项用各自 `next_datagram` 重发 | L1 |
| 连接接受 | `handle_connection_accepted` | `pings` 取该 remote 的 `RemoteReliability::pings`（不再用全局 `pub pings`） | L1 |
| 多连接（loopback） | 1 server（max 8）+ client A(guid 2002) + client B(guid 3003) | 两端全部 CONNECTED；server 收到两个 NEW_INCOMING_CONNECTION（guid 2002/3003）；A/B 各自 payload 到达 server（事件 guid 对应）；server 分别单播回发 → 只有目标 client 收到 | L1 |
| 既有行为 | 单连接握手/ping/pong/广播/分片重组/NAK | 保持通过 | L1 |

## 3. 源行为笔记

- 源 `RemoteSystemStruct`（RakPeer.h:606-640）内嵌 `ReliabilityLayer reliabilityLayer` 以及 `pingAndClockDifferential[]`、
  `lowestPing`、`nextPingTime` 等字段——可靠性状态天然是 per remote 的。
- 源 `ReliabilityLayer` 持有 `congestionManager`、`orderingWriteIndex/orderedWriteIndex`、`acknowlegements`、
  `hasReceivedPacketQueue`、`splitPacketChannelList`、`orderingHeaps`、`resendList`/`resendBuffer`、
  `sendReliableMessageNumberIndex` 等（见 `ReliabilityLayer.h`）；本卡只把已实现的子集按 remote 分桶。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`：
  - 新结构 `RemoteReliability { window, ordered_rx, ack_state, send_layer, reassembler, pings, next_datagram_number, next_reliable_message_number, pending }` + `new()` + `next_datagram()`；
  - `UdpRakPeer::reliability: HashMap<(u32, u16), RemoteReliability>`（替换原全局字段 `pings/next_datagram_number/next_reliable_message_number/ack_state/window/ordered_rx/send_layer/reassembler/pending`）；
  - `remote_key`/`remote_state_mut`；`send_internal` 按 target 取桶并用字段分离借用绕开 `&mut self` 冲突；
  - `send_pending_via(transport, p, datagram_number)` 改为不借用 self 的自由关联函数；`resend_nak_ranges(state, transport, ranges, now)` 改为接收 `&mut RemoteReliability`；
  - `handle_connected_datagram` 按 sender 取桶（ACK/NAK/回 ACK）；`deliver_internal_packet` 按 sender 取桶做窗口去重/分片重组/有序；`deliver_ordered` 合并入 `deliver_internal_packet`；
  - `handle_connection_accepted` 使用该 remote 的 `pings`；
  - `update(now)` 超时重发遍历 `self.reliability.values_mut()`。
- 测试：`tests/udp_peer.rs` 新增 `two_clients_share_one_server_with_isolated_reliability_state`；模块内 `nak_tests` 改为通过 per-remote 桶读写 pending（NAK 由 rx 端发出以匹配 key）。
- 差异（登记）：
  - remote 桶以 `(ip, port)` 为 key，未在 remote 槽位释放/重连时清空（源 `DereferenceRemoteSystem`/`Reset` 会清理）；
  - `pings` 不再作为 `UdpRakPeer` 的公开字段（per-remote 内部），对外测试若需查询须经实例方法（当前无调用者）；
  - 源 reliabilityLayer 的 `congestionManager`/`resendList`/`datagramHistory`/`acknowlegements` 统计等完整状态仍未建模；
  - 无多 socket/多线程，仍是单线程 `update()` 驱动。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 1 server + 2 clients 握手成功（双端 CONNECTED），server 两个 remote 槽位 guid 正确
- [x] 各自发送的用户数据到达 server 且事件 guid 对应
- [x] server 分别单播回发 → 各自只收到自己的数据（per-remote 状态隔离，无串台）
- [x] 单连接既有测试（握手/ping/pong/广播/分片重组/NAK 单测）保持通过
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：可靠性层状态 per-remote 化（多连接） |
| 测试 | `cargo test -p mc-net --test udp_peer` **2/2**（原单连接 + 新的多连接隔离）；`mc-net --lib` **155/155** |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-045：NAK 生成（丢包检测）或 `Update` 多消息打包（`DatagramAssembly`）或 `RunUpdateCycle` 主循环 + `RakNetInstance` 接线 |
