---
id: PORT-NET-026
title: "RakNet 协议子集阶段 2o：ReliabilityLayer datagram 组包记账（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/datagram_assembly.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_datagram_assembly.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/datagram_assembly_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-017]
equivalence: L0
estimate: 1d
---

## 1. 目标

ADR-002 阶段 2o：移植 `ReliabilityLayer` 的 datagram 组包记账辅助：
`ResetPacketsAndDatagrams`（:3322-3330）、`PushPacket`（:3332-3353）、`PushDatagram`（:3355-3376）、
`TagMostRecentPushAsSecondOfPacketPair`（:3378-3387）、`AckTimeout`（:3298-3303）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| `push_packet` | - | dataBits/headerBits/isReliable | `bits = (BITS_TO_BYTES(data)+BITS_TO_BYTES(header))*8`；`dsf += bits`；`adsf += bits`；pushed 包 +1；`toDealloc.push(!isReliable)` | L0 |
| `push_datagram` | `dsf > 0` | - | `boundaries.push(packets.len())`；`isPair.push(false)`；`sizesInBytes.push(dsf>>3)`；`dsf=0` | L0 |
| `push_datagram` | `dsf == 0` | - | 无操作 | L0 |
| `tag_most_recent_push_as_second_of_packet_pair` | `isPair.len() >= 2` | - | 最后两个置 true，返回 true | L0 |
| 同上 | `isPair.len() < 2` | - | 返回 false，不改 | L0 |
| `reset_packets_and_datagrams` | - | - | 清 5 个列表、`dsf=0`；**保留 `adsf`**（由 Update 显式清零） | L0 |
| `ack_timeout` | - | last(u32)/cur(u64)/timeout(u32) | `(last - cur) > 10000 && cur - last > timeout`，64 位无符号回绕 | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.h:552-553`：`BitSize_t datagramSizeSoFar; BitSize_t allDatagramSizesSoFar;`（`BitSize_t = uint32_t`，RakNetTypes.h:89）。
- `PushPacket`（:3332-3353）：`bitsForThisPacket = BYTES_TO_BITS(BITS_TO_BYTES(dataBitLength)+BITS_TO_BYTES(headerLength))`；
  `datagramSizeSoFar += bitsForThisPacket; allDatagramSizesSoFar += bitsForThisPacket; packetsToSendThisUpdate.Push(packet);
  packetsToDeallocThisUpdate.Push(isReliable==false);`；最后 `congestionManager.OnSendBytes(time, BITS_TO_BYTES(data)+BITS_TO_BYTES(header))`
  （本构建 `CCRakNetSlidingWindow::OnSendBytes` 为空实现，PORT-NET-017）。
- `PushDatagram`（:3355-3376）：仅当 `datagramSizeSoFar>0` 执行 5 步（记录边界=当前包数、pair=false、size=dsf>>3、dsf=0）。
- `TagMostRecentPushAsSecondOfPacketPair`（:3378-3387）：`isPair.Size()>=2` 时最后两个 true。
- `ResetPacketsAndDatagrams`（:3322-3330）：清 `packetsToSendThisUpdate`/`packetsToDeallocThisUpdate`/
  `packetsToSendThisUpdateDatagramBoundaries`/`datagramsToSendThisUpdateIsPair`/`datagramSizesInBytes`，`datagramSizeSoFar=0`。
- `AckTimeout`（:3298-3303）：`(timeLastDatagramArrived - curTime) > 10000 && curTime - timeLastDatagramArrived > timeoutTime`；
  `RakNet::Time=uint64_t`（`__GET_TIME_64BIT==1`，RakNetDefines.h:12）、`TimeMS=uint32_t` → 第一项按 u64 提升，`last<cur` 时回绕为巨大值。

## 4. 映射设计

- `crates/mc-net/src/raknet/datagram_assembly.rs`（新）：
  - `AssembledPacket { data_bit_length, header_length }`；
  - `DatagramAssembly`：`new / reset_packets_and_datagrams / push_packet / push_datagram /
    tag_most_recent_push_as_second_of_packet_pair / datagram_size_so_far / all_datagram_sizes_so_far /
    set_all_datagram_sizes_so_far / packets / to_dealloc / boundaries / is_pair / sizes_in_bytes`；
  - 自由函数 `ack_timeout(last: u32, cur: u64, timeout: u32) -> bool`。
- golden：`golden_gen.cpp` 新增 `make_datagram_assembly_cases()`（复刻），操作程序
  `p`/`d`/`t`/`r`/`a`/`at`/`s`；`net/datagram_assembly_cases.json`（8 组程序）；manifest files 191 → **192**。
- 差异：
  - 源 `packetsToSendThisUpdate` 存 `InternalPacket*`（含释放语义）→ Rust 存 `AssembledPacket` 值副本；
  - `congestionManager.OnSendBytes` 不建模（空实现）；
  - 源 `allDatagramSizesSoFar=0` 在 Update 中显式设置（:1788/:1875）→ 提供 `set_all_datagram_sizes_so_far`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] push_packet 的位计算/累加/入列（含 isReliable 决定 toDealloc）
- [x] push_datagram 的边界/大小与 dsf=0 时无操作
- [x] tag pair 的 >=2 条件与重复置位
- [x] reset 清 5 列表与 dsf，但保留 adsf
- [x] ack_timeout 的 u64 回绕与双条件（golden 10 例）
- [x] 零长度包推入后 dsf 仍 0 → push_datagram 无操作
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2o：datagram 组包记账 |
| golden | 新增 `net/datagram_assembly_cases.json`（8 组程序）→ files=192；`golden_datagram_assembly` 1/1；共 **23** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **123/123**（新增 datagram_assembly 5） |
| 关键发现（golden 锁定） | `bits = BITS_TO_BYTES(data+BITS_TO_BYTES(header))*8`（按字节截断后乘 8）；`ResetPacketsAndDatagrams` 不清 `allDatagramSizesSoFar`；`PushDatagram` 在 dsf==0 时无操作；`AckTimeout` 在 `last < cur` 时第一条件因 u64 回绕为真，结果由第二条件决定；相等时间 → false |
| confirm | `python tools/golden/verify.py` files=192 |
| 后续 | PORT-NET-027：`RakPeer::ProcessOfflineNetworkPacket` 主流程或 `ReliabilityLayer::Update` 的 ACK/NAK 处理（`SendACKs` / `HandleAckReceipt`）；最后阶段 3 UDP 套接字与主循环 |
