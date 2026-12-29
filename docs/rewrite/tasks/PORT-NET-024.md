---
id: PORT-NET-024
title: "RakNet 协议子集阶段 2m：ReliabilityLayer::Send 发送管线组合（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/send_layer.rs
  - crates/mc-net/src/raknet/send_state.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_send_layer.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/send_layer_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-018, PORT-NET-020]
equivalence: L0
estimate: 2d
---

## 1. 目标

ADR-002 阶段 2m：把已移植的部件组合为源 `ReliabilityLayer::Send`（ReliabilityLayer.cpp:1442-1586）的发送管线：
参数修正 → 分片判定与 reliability 升级 → 写索引分配 → 分片或入队 → 堆权重与发送缓冲统计；
并补充 `OutgoingPacketBuffer` 的 `start_series`/`push_series`（DS_Heap.h:42、:74-119，供 `SplitPacket` 使用）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 参数修正 | - | reliability/priority/channel | `reliability > 7 → RELIABLE(2)`；`priority > 4 → HIGH_PRIORITY(1)`（Rust 另将 4 归 1，安全差异）；`channel >= 32 → 0` | L0 |
| bits==0 | - | - | 返回 false；不分配、不入队、不统计 | L0 |
| 分片判定 | - | bits / congestion MTU | `maxData = (MTU_cong - 9) - 23`；`BITS_TO_BYTES(bits) > maxData` → split | L0 |
| 分片升级 | split=true | reliability | `0→2`、`1→4`、`5→6`（在写索引分配**之前**） | L0 |
| 写索引 | - | 升级后的 reliability | 同 PORT-NET-020（sequenced 不递增 ordered；ordered 递增并清 sequenced） | L0 |
| 分片路径 | split=true | data | `SplitPacket` 产出 count 个分片（id=splitPacketId，随后 +1）；`StartSeries()` 后逐片 `GetNextWeight(priority)` + `PushSeries`；每片 `messageInSendBuffer[p]++`、`bytesInSendBuffer[p] += bits>>3` | L0 |
| 非分片路径 | split=false | data | `GetNextWeight(priority)` + `Push`；统计 +1 与 +bits>>3；单 chunk split 字段为 0 | L0 |
| MTU 换算 | - | reset_mtu | `congestion_mtu = reset_mtu - 28`（`UDP_HEADER_SIZE`）；默认 `DEFAULT_MTU_SIZE = 576` → 548 → maxData 516 | L0 |

## 3. 源行为笔记

- `RakPeer.cpp:92-96` `mtuSizes = {MAXIMUM_MTU_SIZE(1492), 1200, 576}`；`:199` `defaultMTUSize = mtuSizes[2] = 576`。
- `ReliabilityLayer.cpp:349` `Reset(..., MTUSize, ...)`：`congestionManager.Init(GetTimeUS(), MTUSize - UDP_HEADER_SIZE)`（`CCRakNetSlidingWindow.h:41` = 28）。
- `Send`（`:1442-1586`）：`reliability > 7 → RELIABLE`（`:1460`）、`priority > 4 → HIGH_PRIORITY`（`:1463`）、
  `orderingChannel >= 32 → 0`（`:1466`）；`numberOfBitsToSend == 0 → false`（`:1470`）；
  `numberOfBytesToSend = BITS_TO_BYTES(numberOfBitsToSend)`（`:1469`）；
  `maxDataSizeBytes = GetMaxDatagramSizeExcludingMessageHeaderBytes() - BITS_TO_BYTES(GetMaxMessageHeaderLengthBits())`（`:1507`，max 头 184 bits = 23 字节）；
  `splitPacket = numberOfBytesToSend > maxDataSizeBytes`（`:1509`）；split 时升级 reliability（`:1512-1524`）；
  写索引（`:1528-1560`）；split → `SplitPacket(internalPacket); return true;`（`:1562-1572`）；
  否则 `outgoingPacketBuffer.Push(GetNextWeight(priority), internalPacket)` + 统计（`:1579-1582`）；返回 true。
- `SplitPacket`（`:2895`）：`outgoingPacketBuffer.StartSeries();` 后对每片 `PushSeries(GetNextWeight(priority), ...)` + 统计。
- `DS_Heap.h:42` `StartSeries(){optimizeNextSeriesPush=false;}`；`:74-119` `PushSeries`：未优化时从
  `Parent(Size())` 到 `Size()-1` 逐个比较 `weight < heap[i].weight`，任一成立 → 退回 `Push`；否则直接追加并置优化；
  优化状态下直接追加。
- 分片权重示例（golden 锁定）：congestion MTU 40（reset 68）→ maxBlock 8；30 字节 → 4 片，权重 3,3,8,13。

## 4. 映射设计

- `crates/mc-net/src/raknet/send_layer.rs`（新）：
  - 常量 `HIGH_PRIORITY=1`、`UDP_HEADER_SIZE=28`、`MAXIMUM_MTU_SIZE=1492`、`DEFAULT_MTU_SIZE=576`；
  - `SendChunk { weight, data_bit_length, split_packet_index, split_packet_id, split_packet_count, data }`；
  - `SendOutcome { accepted, split, reliability, ordering_channel, ordering_index, sequencing_index, chunks }`；
  - `SendLayerState { ordering: OrderingWriteState, heap: OutgoingPacketBuffer, message_in_send_buffer: [u32;4],
    bytes_in_send_buffer: [f64;4], split_packet_id: u16, congestion_mtu }`；`new(reset_mtu)` / `congestion_mtu()` / `send(...)`。
- `crates/mc-net/src/raknet/send_state.rs`：`OutgoingPacketBuffer` 新增 `optimize_next_series_push` 字段、
  `start_series()`、`push_series(weight, priority)`（复刻 DS_Heap，`isMaxHeap=false`）。
- golden：`golden_gen.cpp` 新增 `make_send_layer_cases()`（复刻 Send 主体，堆用真实 `DS_Heap`，
  含 `StartSeries`/`PushSeries`；分片复用 `msplit_split`；写索引复用 `uint24_t`），
  操作程序 `s:<bits>,<prio>,<rel>,<chan>,<mtu>,<dataHex|->` / `k`（堆顶）/ `q:<chan>`（写索引）/ `st`（统计）；
  `net/send_layer_cases.json`（10 组程序）；manifest files 189 → **190**。
- 差异：
  - 源 `priority > NUMBER_OF_PRIORITIES` 会让 priority==4 在 `GetNextWeight` 处越界（UB）→ Rust 归为 `HIGH_PRIORITY`；
  - `priority` 字段不在 `InternalPacket` 模型内（接口以参数传递）；
  - `makeDataCopy`/内存池/`messageInternalOrder`/`sendReceiptSerial`/`creationTime`/`bpsMetrics` 未建模；
  - `split_packet` 返回 None（源 UB）→ chunks 为空；
  - MTU 尺寸由 `new(reset_mtu)` 固定（源中 `Reset` 才会改）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 非分片入队（权重、统计、chunk 字段）
- [x] 分片判定（516/517 字节边界，reset_mtu 576）与升级（0→2）
- [x] `StartSeries`/`PushSeries` 权重序列（3,3,8,13）与 `splitPacketId` 递增（0→1→2）
- [x] 写索引在升级之后分配（UNRELIABLE_SEQUENCED 分片 → RELIABLE_SEQUENCED）
- [x] 多优先级统计与堆顶观察
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2m：`ReliabilityLayer::Send` 管线 |
| golden | 新增 `net/send_layer_cases.json`（10 组程序）→ files=190；`golden_send_layer` 1/1；共 **21** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **113/113**（新增 send_layer 4） |
| 关键发现（golden 锁定） | 默认 MTU 576 → congestion 548 → maxData 516（517 字节即分片）；分片用 `StartSeries`+`PushSeries` 权重 3,3,8,13；`splitPacketId` 每次分片 +1；ordered 包分片写索引 oi 递增；`UNRELIABLE_SEQUENCED` 分片升级为 `RELIABLE_SEQUENCED` 且按 sequenced 分配（oi 不递增、si 递增） |
| confirm | `python tools/golden/verify.py` files=190 |
| 后续 | PORT-NET-025：`ReliabilityLayer::Update` 的 datagram 组包/发送（`PushDatagram`/`SendBitStream`）或 `RakPeer::ProcessOfflineNetworkPacket` 主流程；最后阶段 3 UDP 套接字与主循环 |
