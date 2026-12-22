---
id: PORT-NET-022
title: "RakNet 协议子集阶段 2k：ordered/sequenced 接收投递状态（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/ordered_receive.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_ordered_receive.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/ordered_receive_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-018, PORT-NET-021]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2k：移植 `HandleSocketReceiveFromConnectedPlayer` 中的 ordered/sequenced 接收投递状态
（ReliabilityLayer.cpp:1207-1379）：`orderedReadIndex[32]`、`highestSequencedReadIndex[32]`、
`heapIndexOffsets[32]`、`orderingHeaps[32]`（min-heap）与投递/缓存/丢弃判定。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 非三类 | - | reliability ∉ {RELIABLE_ORDERED, RELIABLE_SEQUENCED, UNRELIABLE_SEQUENCED} | NotHandled（调用方走常规投递） | L0 |
| 既定号 sequenced | `orderingIndex == orderedReadIndex[ch]` | `!IsOlderOrderedPacket(seq, highestSequenced[ch])` | 更新 highest、投递 1 个；否则丢弃 | L0 |
| 既定号 ordered | `orderingIndex == orderedReadIndex[ch]` | - | 投递自身、`orderedReadIndex++`、`highestSequenced=0`，然后从堆弹出直到 `heap.peek().orderingIndex != orderedReadIndex`；弹出的 ordered → `orderedReadIndex++`，否则 → `highestSequenced=seq` | L0 |
| 更大序号缓存 | `!IsOlderOrderedPacket(oi, orderedReadIndex)` | 堆空时 `heapIndexOffset = orderedReadIndex` | `hole = oi - heapIndexOffset`（24 位）；`weight = hole*1048576 + (sequenced ? seq : 1048575)`；push 入 min-heap | L0 |
| 过旧 | `IsOlderOrderedPacket(oi, orderedReadIndex)` | - | Dropped | L0 |
| channel 越界 | channel >= 32 | - | Dropped（源此前的 corrupt check 保证 <32） | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.h:447-451`：`OrderingIndexType orderedReadIndex[NUMBER_OF_ORDERED_STREAMS]`、
  `highestSequencedReadIndex[...]`、`Heap<reliabilityHeapWeightType, InternalPacket*, false> orderingHeaps[...]`、
  `heapIndexOffsets[...]`；`InitializeVariables`（:376-379）清零。
- `:1207-1234`：进入条件 `reliability == RELIABLE_SEQUENCED || UNRELIABLE_SEQUENCED || RELIABLE_ORDERED`。
- `:1236-1276`：`if (orderingIndex == orderedReadIndex[ch])` 且 sequenced：
  `if (!IsOlderOrderedPacket(sequencingIndex, highestSequencedReadIndex[ch])) { highest = sequencingIndex;` 投递 `}`
  `else {` 释放丢弃 `}`。
- `:1277-1335`：ordered 分支：`outputQueue.Push(packet); orderedReadIndex[ch]++; highestSequenced[ch]=0;`
  `while (orderingHeaps[ch].Size()>0 && orderingHeaps[ch].Peek()->orderingIndex==orderedReadIndex[ch]) {
  p=Pop(); outputQueue.Push(p); if (p->reliability==RELIABLE_ORDERED) orderedReadIndex[ch]++;
  else highestSequenced[ch] = p->sequencingIndex; }`。
- `:1337-1371`：`else if (IsOlderOrderedPacket(orderingIndex, orderedReadIndex[ch])==false)`：
  `if (heap empty) heapIndexOffsets[ch] = orderedReadIndex[ch];
  hole = orderingIndex - heapIndexOffsets[ch]; weight = hole * 1048576;
  weight += (sequenced ? sequencingIndex : 1048576-1); Push(weight, packet);`
  （`:1353` 处 `weight = orderedHoleCount * 1000000`? 实际为 `weight=orderedHoleCount*1048576;`，源 :1353 见下）。
- `:1372-1379`：否则过旧 → 释放丢弃。
- 堆为 `DS_Heap` 最小堆（`isMaxHeap=false`）：:61-231 的 push/pop 规则（父>子才交换；等值不换）。

## 4. 映射设计

- `crates/mc-net/src/raknet/ordered_receive.rs`（新）：
  - `OrderedReceiveAction { NotHandled, Delivered, Buffered, Dropped }`；
  - `OrderedReceiveState`（`new / process / take_output / output_len / ordered_read_index / highest_sequenced_read_index / heap_index_offset / heap_len / heap_peek_weight`），内部 32 个 `Vec<(u64, InternalPacket)>` 最小堆复刻 DS_Heap push/pop。
- golden：`golden_gen.cpp` 新增 `make_ordered_receive_cases()`（复刻，堆用真实 `DS_Heap`，
  复用 PORT-NET-018 的 `msplit_is_older`），操作程序 `p:<rel>,<chan>,<oi>,<si>,<tag>` →
  输出 `<action>,<orderedRead hex6>,<highestSeq hex6>,<heapLen>,<delivered tags>`；
  `net/ordered_receive_cases.json`（7 组程序）；manifest files 187 → **188**。
- 差异：
  - 源 `goto CONTINUE_SOCKET_DATA_PARSE_LOOP`/fallthrough → Rust 返回枚举 + 输出队列；
  - 源释放包/内存池与 bpsMetrics 未建模；
  - 源 corrupt-channel 已在前置处理（PORT-NET-021）→ 本状态机对 channel>=32 返回 Dropped（安全差异）；
  - 堆 pop 返回 clone（源为指针）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] ordered 乱序缓存 + 顺序到达排空（golden 锁定 delivered 序列与 heap 状态）
- [x] sequenced 投递与迟到丢弃（IsOlderOrderedPacket）
- [x] 缓存权重 = `hole*1048576 + (seq 或 1048575)`（ sequenced 先于同 hole 的 ordered 弹出）
- [x] 缓存排空不推进 orderedReadIndex（弹出非 ordered 时只更新 highestSequenced）
- [x] 过旧包丢弃、非三类 NotHandled、channel 越界 Dropped
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2k：ordered/sequenced 接收投递 |
| golden | 新增 `net/ordered_receive_cases.json`（7 组程序）→ files=188；`golden_ordered_receive` 1/1；共 **19** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **104/104**（新增 ordered_receive 4） |
| 关键发现（golden 锁定） | 缓存权重 `hole*1048576 + (sequenced? seq : 1048575)` → 同 hole 的 sequenced 先于 ordered 弹出；排空时弹出 sequenced 不推进 orderedReadIndex，只更新 highestSequenced；`IsOlderOrderedPacket(si, highest)` 为 false 时（含相等）重复 sequenced 仍投递 |
| confirm | `python tools/golden/verify.py` files=188 |
| 后续 | PORT-NET-023：`RakPeer` 连接状态机（RemoteSystemStruct::ConnectMode）或 `ReliabilityLayer::Send` 打包/入队；最后阶段 3 UDP 套接字与主循环 |
