---
id: PORT-NET-048
title: "阶段 3 接线：Update 多消息打包（send_internal 入队 + flush_outgoing 按权重合并进数据报，M5，L1 单元测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
depends_on: [PORT-NET-016, PORT-NET-020, PORT-NET-024, PORT-NET-042, PORT-NET-044]
equivalence: L1
estimate: 1d
---

## 1. 目标

ADR-002 阶段 3：把 `UdpRakPeer` 的发送从「一条消息一个数据报、立即发送」改为源的 `Update` 模型：
`send_internal` 只把消息放入 `outgoingPacketBuffer`（`SendLayerState::heap` + 本体队列），
`update()` 末尾 `flush_outgoing` 按堆权重取出消息，合并进同一 datagram（受 `congestion_mtu` 预算限制），
超过预算时先发送当前 datagram。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 入队 | `send_internal(payload, priority, reliability, channel, target, now)` | `SendLayerState::send`（修正/分片/写索引/堆 weight）→ 每片生成 `InternalPacket`（分配可靠消息号）→ 存入该 remote 的 `outgoing[(weight, 修正priority)]`（FIFO）；**不立即发送**；返回 accepted | L1（`send_layer`/`send_state` L0 golden 锁定；`priority` 修正复制 send_layer 规则） |
| 打包 | `update(now)` 末尾 `flush_outgoing`：遍历各 remote | 当 `outgoing` 非空：`heap.pop()` → `(weight, priority)` → 取对应 `outgoing` 队列首包；序列化到临时 `BitStream` 测得 `packet_bits`；若当前 datagram 已有内容且 `used + packet_bits > congestion_mtu*8` → 先发送当前 datagram（并登记其 pending）；新 datagram = `next_datagram` + `DatagramHeaderFormat` 头，再 `write_to_bit_stream` 追加 | L1 |
| pending 登记 | 数据报发送时 | 该 datagram 内每条可靠消息（含分片）生成 `PendingReliable`（datagram_number=所在数据报号、message/ordering/sequencing/split 元数据、target、sent_at=now） | L1 |
| 多消息打包 | 3 条小消息（ReliableOrdered） | 同一个 datagram 内含 3 个 internal packets（顺序=权重/入队顺序）；一个 `DatagramHeaderFormat` 头 | L1 |
| 预算 | 消息总位数超过 `congestion_mtu*8`（默认 548*8） | 拆成多个 datagram（前面的先发） | L1 |
| 既有行为 | 握手/用户数据/分片重组/NAK/超时重发/ping/pong | 发送变 update 时 flush（`send()` 后需一次 `update` 才会发出）；循环测试保持通过 | L1 |

## 3. 源行为笔记

- `ReliabilityLayer::Update`（ReliabilityLayer.cpp:1770-2140）：取 `outgoingPacketBuffer` 堆顶（权重最小）消息；
  用 `DatagramAssembly`/`datagramSizeSoFar` 判断预算（`MTUSize - UDP_HEADER_SIZE`）；超预算时先发当前数据报；
  每数据报内可放多条 internal packets；发送时记录 `datagramHistory`（datagramNumber → messageNumbers）用于 ACK/重发；
  消息号在 :1957 分配（`sendReliableMessageNumberIndex`；本卡挪到 `send_internal` 入队时为该片分配，语义等价：可靠类各自号）。
- 每条 internal packet 写出用 `WriteToBitStreamFromInternalPacket`（:2489-2556，PORT-NET-015 L1/golden 已有 port）。
- `DatagramHeaderFormat` 的 `isACG/isNAK/isPacketPair/isContinuousSend/needsBAndAs` 数据报字段保持默认 false（同 PORT-NET-040）。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`：
  - `RemoteReliability` 新增 `outgoing: HashMap<(u64, u8), VecDeque<InternalPacket>>`（其 `new()` 初始空）；
  - `send_internal`：去掉原「立即发送 + 立即记录 pending」循环；按 `SendLayerState::send` 的 priority 修正规则计算 `prio`（`> NUMBER_OF_PRIORITIES` 或 `>= NUMBER_OF_PRIORITIES` → `HIGH_PRIORITY`），把每片 `InternalPacket`（消息号在入队时分配）放入 `outgoing[(chunk.weight, prio)]`；`now_ms` 改名 `_now_ms`（pending 的 sent_at 改在 flush 时以当前 now 填）；
  - 新增 `flush_outgoing(now_ms)`（含 `is_reliable` 闭包）；`update()` 末尾（重发循环后）调用；
  - 导入 `send_layer::HIGH_PRIORITY`、`send_state::NUMBER_OF_PRIORITIES`（去掉未用 `NUMBER_OF_ORDERED_STREAMS`）。
- 测试：`udp_peer.rs` 模块内 `packing_tests::multiple_small_messages_share_one_datagram`（3 条 `[129,i]` ReliableOrdered → 一个 datagram 内 3 个 internal packets 按序）；`remote_health_tests::connected_remote_gets_reliable_heartbeat_ping_and_scheduled_ping` 改为循环解析 datagram 内多个 internal packets（心跳 RELIABLE 与调度 UNRELIABLE 现在被打包进同一数据报）。
- 差异（登记）：
  - 未使用 `DatagramAssembly` 结构（等价的手动预算：`congestion_mtu` 字节上限；预算按 `write_to_bit_stream` 实测位数）；
  - 预算比较以 `congestion_mtu()*8` 为界（源 `MTUSize - UDP_HEADER_SIZE`；数据报 payload 含 4 字节数据报头）；
  - 无 `datagramHistory`/带宽统计/`isPacketPair`/`isContinuousSend`/`needsBAndAs` 标志；
  - `send()` 现在为异步发送：`send()` 返回 accepted 后需调用 `update()` 才会真正发出（集成测试的 update 循环即满足）；
  - 源 `messagesInResendBuffer` 统计未维护（health 用 `pending.is_empty()` 近似）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 3 条小消息合并进 1 个 datagram（按顺序 3 个 internal packets）
- [x] 既有 lib（含 remote_health_tests）与 udp_peer 集成 2/2 保持通过
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：Update 多消息打包（入队 + flush） |
| 测试 | `mc-net --lib` **161/161**（新增 packing_tests 1；remote_health_tests 心跳测试改为多包解析）；`udp_peer` 集成 **2/2** |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-049：`RakNetInstance` 端到端接线（host/connect/announce/run_events + UdpRakPeer loopback）或 `RunUpdateCycle` 剩余分支 |
