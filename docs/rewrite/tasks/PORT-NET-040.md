---
id: PORT-NET-040
title: "阶段 3 接线：可靠性层数据报封装（DatagramHeaderFormat + WriteToBitStreamFromInternalPacket）打通 CONNECTION_REQUEST→ACCEPTED→NEW_INCOMING_CONNECTION（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
  - crates/mc-net/tests/udp_peer.rs
depends_on: [PORT-NET-015, PORT-NET-016, PORT-NET-039]
equivalence: L1
estimate: 1d
---

## 1. 目标

ADR-002 阶段 3 接线：给 `UdpRakPeer` 加入**可靠性层单包数据报封装/解析**（源 `ReliabilityLayer::Update` 的
datagram 组装 + `SendBitStream`，以及 `HandleSocketReceiveFromConnectedPlayer` 的 datagram 头部解析 +
`CreateInternalPacketFromBitStream` 循环），使 `ID_CONNECTION_REQUEST`（RELIABLE）、
`ID_CONNECTION_REQUEST_ACCEPTED`/`ID_NEW_INCOMING_CONNECTION`（RELIABLE_ORDERED）与
`ID_CONNECTED_PING`（UNRELIABLE）走数据报路径，loopback 完整握手到双方 `CONNECTED`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 发送数据报 | payload/reliability/ordering_channel/target | `DatagramHeaderFormat{is_ack=false,is_nak=false,...}` serialize + `write_to_bit_stream(InternalPacket)` → `UdpTransport::send_to`；`datagram_number` 递增（u24 回绕） | L1（各段落 L0 golden 已锁定） |
| 接收数据报 | 非离线 UDP 数据 | `DatagramHeaderFormat::deserialize`；`!is_valid` 或 `is_ack`/`is_nak` → 忽略；否则循环 `create_internal_packet_from_bit_stream` 逐包分派 | L1 |
| 内部包分派 | remote mode | `UNVERIFIED_SENDER` + `ID_CONNECTION_REQUEST` → `handle_connection_request`；`REQUESTED_CONNECTION` + `ID_CONNECTION_REQUEST_ACCEPTED` → `handle_connection_accepted`；`HANDLING_CONNECTION_REQUEST` + `ID_NEW_INCOMING_CONNECTION` → `handle_new_incoming_connection`；其余忽略 | L1 |
| 可靠性取值 | 源 `SendImmediate` 调用点 | `CONNECTION_REQUEST` → `RELIABLE(2)`（:4617）；`ACCEPTED`（OnConnectionRequest）→ `RELIABLE_ORDERED(3)`（:3201）；`NEW_INCOMING_CONNECTION` → `RELIABLE_ORDERED`（:5680）；`CONNECTED_PING` → `UNRELIABLE(0)`（:3728-3741） | L1 |
| 握手完成 | loopback 两实例 | client 收到 `ID_CONNECTION_REQUEST_ACCEPTED` 事件；server 收到 `ID_NEW_INCOMING_CONNECTION` 事件；两边 remote `connect_mode == CONNECTED`；server 槽位 guid=client guid、client 槽位 guid=server guid | L1 |
| `ping`/`__unconnected ping` | - | 仍为离线 UDP 报文（不变） | L1 |
| `send(...)` | - | 仍返回 false（用户数据经 `SendLayerState`/可靠性状态机发送尚未接线） | L1 |

## 3. 源行为笔记

- 数据报组装（`ReliabilityLayer.cpp:1590-2140` 子集）：`DatagramHeaderFormat` 写 isValid(1)/isACK(0)/isNAK(0)/
  isPacketPair/isContinuousSend/needsBAndAs → 对齐 → datagramNumber(uint24 LE)，随后逐 internal packet
  `WriteToBitStreamFromInternalPacket`（:2489-2556）。
- 数据报接收（`HandleSocketReceiveFromConnectedPlayer` :671-679 及后续 `CreateInternalPacketFromBitStream` 循环 :881-）：
  `dhf.Deserialize`；`isValid==false` 回调错误并 return；`isACK`/NAK 分支分别处理（本卡忽略）；
  数据报体内循环 parse internal packet。
- 连接流程消息的可靠性取值见 §2 表（源 `SendImmediate` 调用参数）；`SendImmediate` 经可靠性层发送：
  `RELIABLE`/`RELIABLE_ORDERED` 分配可靠消息号，`UNRELIABLE` 无消息号。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`：
  - 字段 `next_datagram_number: u32`；
  - `send_internal(payload, reliability, ordering_channel, target)`：构造 `InternalPacket{reliability, data_bit_length = len*8, data, ordering_channel}` → `DatagramHeaderFormat{datagram_number, ..default}`.serialize → `write_to_bit_stream` → `send_raw`；
  - `handle_connected_datagram(data, sender, now)` + `dispatch_internal_packet(packet, sender, now)`；
  - `handle_reply_2` 的 `CONNECTION_REQUEST`、`handle_connection_request` 的应答、`handle_connection_accepted` 的 `NEW_INCOMING_CONNECTION`/`CONNECTED_PING` 改走 `send_internal`。
- 测试：`tests/udp_peer.rs` 改为断言完整握手（client ACCEPTED 事件、server NEW_INCOMING 事件、双端 CONNECTED、guid 映射）
  + ping/pong + `send` 仍返回 false。
- 差异（登记）：
  - 未实现可靠性状态机：不分配可靠消息号（`reliable_message_number=0`）、不维护重发队列/ACK/NAK/分片/排序队列/
    `ReceiveWindow`/`OrderedReceiveState`；接收端**不校验**消息号/顺序，直接分派；
  - `DatagramHeaderFormat` 字段（isContinuousSend/needsBAndAs/isPacketPair）恒为 false；`datagram_number` 独立计数；
  - 发送不按 MTU 分片/打包多条消息，一条消息一个数据报；
  - `ACK`/`NAK` 数据报被忽略；
  - 用户数据 `send()` 仍未接线（返回 false）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] loopback 完整握手：REQUEST_1→REPLY_1→REQUEST_2→REPLY_2→CONNECTION_REQUEST→ACCEPTED→NEW_INCOMING_CONNECTION 至双方 CONNECTED
- [x] client/server 事件（ACCEPTED / NEW_INCOMING）与 guid 映射
- [x] ping/pong 仍工作；send 仍返回 false
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：可靠性层数据报封装接线 |
| 测试 | `cargo test -p mc-net --test udp_peer` **1/1**（完整握手至双端 CONNECTED）；`mc-net --lib` **153/153** |
| golden | 无新增（`DatagramHeaderFormat`/`write_to_bit_stream`/`create_internal_packet_from_bit_stream` 均已有 L0 golden）；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-041：可靠性状态机接线（消息号/ACK-NAK/重发/排序/分片）与用户数据 `send/receive`；`RunUpdateCycle` 主循环 |
