---
id: PORT-NET-018
title: "RakNet 协议子集阶段 2g：ReliabilityLayer 分片与有序判定（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/split.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_split.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/split_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-015, PORT-NET-017]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2g：移植 `ReliabilityLayer.cpp` 的分片与有序判定纯函数：
`IsOlderOrderedPacket`（:2778-2799）、`SplitPacket`（:2805-2910）、`Send` 的分片判定与
reliability 升级（:1469、:1504-1524）、`GetMaxDatagramSizeExcludingMessageHeaderBytes/Bits`
（:3776-3791）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| MTU 辅助 | - | mtu | `bytes = mtu - 9`、`bits = bytes*8`、`maxData = bytes - 23`（max 头 184 bit） | L0 |
| `needs_split` | - | dataBits/mtu | `BITS_TO_BYTES(bits) > maxData` | L0 |
| reliability 升级 | - | 0..7 | 0→2、1→4、5→6，其余不变 | L0 |
| `IsOlderOrderedPacket` | - | new/waiting（u24） | `waiting > 0x7FFFFF`：`new >= waiting-0x7FFFFF+1 && new < waiting`；否则 `new >= waiting-0x800000 || new < waiting`（24 位回绕） | L0 |
| `SplitPacket` 计数 | - | dataBits/mtu | `dataLen = bits>>3`；`maxBlock = (mtu-9)-23`；`count = (dataLen-1)/maxBlock+1` | L0 |
| `SplitPacket` 分片字段 | - | - | `byteOffset=i*maxBlock`、`bytesToSend=min(剩余,maxBlock)`；若 `bytesToSend != maxBlock` → `bits = 原bits - i*(maxBlock<<3)`，否则 `bytesToSend<<3`；id 为传入值；`splitPacketCount`=count；索引 i | L0 |
| `SplitPacket` 返回值 | - | - | `nextSplitPacketId = id+1`（u16 回绕） | L0 |
| `SplitPacket` 失败 | - | dataLen=0 或 maxBlock=0 | None（源下溢/除零 UB） | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.cpp:3776-3786` `GetMaxDatagramSizeExcludingMessageHeaderBytes`：
  `congestionManager.GetMTU() - DatagramHeaderFormat::GetDataHeaderByteLength()`（9）；
  `:3788-3791` `Bits = bytes * 8`。
- `:1507` `maxDataSizeBytes = GetMaxDatagramSizeExcludingMessageHeaderBytes() -
  BITS_TO_BYTES(GetMaxMessageHeaderLengthBits())`（184>>3 = 23）：
  `:1509` `splitPacket = numberOfBytesToSend > maxDataSizeBytes`（`numberOfBytesToSend =
  BITS_TO_BYTES(numberOfBitsToSend)`，:1469）。
- `:1512-1524` 升级：`UNRELIABLE→RELIABLE`、`UNRELIABLE_WITH_ACK_RECEIPT→RELIABLE_WITH_ACK_RECEIPT`、
  `UNRELIABLE_SEQUENCED→RELIABLE_SEQUENCED`（`UNRELIABLE_SEQUENCED_WITH_ACK_RECEIPT` 行被注释）。
- `:2778-2799` `IsOlderOrderedPacket`：`maxRange = (uint24_t)(uint32_t)-1 = 0xFFFFFF`；
  `half = maxRange/2 = 0x7FFFFF`；`waiting > half` 分支：`new >= waiting-half+1 && new < waiting`；
  否则：`new >= waiting-(half+1) || new < waiting`（uint24 减法回绕）。
- `:2805-2910` `SplitPacket`：先把 `splitPacketCount=1`（让头长计入 split 头）→
  `headerLength = BITS_TO_BYTES(GetMessageHeaderLengthBits(packet))`；
  `dataByteLength = BITS_TO_BYTES(dataBitLength)`；
  `maximumSendBlockBytes = GetMaxDatagramSizeExcludingMessageHeaderBytes() -
  BITS_TO_BYTES(GetMaxMessageHeaderLengthBits())`（注意：**始终用最大头 23 字节**，与 reliability 无关）；
  `splitPacketCount = (dataByteLength-1)/maximumSendBlockBytes + 1`；每个分片：
  `byteOffset = index*maximumSendBlockBytes`、`bytesToSend = min(dataByteLength-byteOffset, maxBlock)`、
  `data = 原数据+byteOffset`（引用共享内存）；`if bytesToSend != maxBlock → dataBitLength =
  原bits - index*(maxBlock<<3) else bytesToSend<<3`；`splitPacketIndex=index; splitPacketId=当前;
  splitPacketCount=count`；循环后 `splitPacketId++`（u16 回绕）。

## 4. 映射设计

- `crates/mc-net/src/raknet/split.rs`（新）：
  - `bits_to_bytes`、`max_datagram_size_excluding_message_header_bytes/bits`、`max_data_size_bytes`、
    `needs_split`、`split_reliability_upgrade`、`is_older_ordered_packet`；
  - `SplitChunk { split_packet_index, split_packet_id, split_packet_count, data_bit_length, data }`、
    `SplitResult { chunks, next_split_packet_id }`、`split_packet(packet, mtu, split_packet_id)`。
- golden：`golden_gen.cpp` 新增 `make_split_cases()`（复刻 IsOlderOrderedPacket 与 SplitPacket 纯计算，
  uint24_t 用真实类型）；`net/split_cases.json`（older 10 + split 8 + upgrade 8 + needs_split 5 + mtu 3 = 34 例）；
  manifest files 183 → **184**。
- 差异：
  - `dataByteLength == 0`（源 `(dataByteLength-1)` 无符号下溢）或 `maxBlock <= 0`（源除零）→ Rust `None`；
  - 分片数据超出原数据长度时源越界读 → Rust 填 0；
  - 源共享内存引用（`AllocInternalPacketData` 引用计数）→ Rust 拷贝 Vec（语义等价）；
  - `outgoingPacketBuffer`/统计/池分配/消息序号（`messageInternalOrder`）属状态机，不在本卡。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] MTU 辅助与 `needs_split` 边界（1368/1369 字节）
- [x] reliability 升级（8 种）
- [x] `IsOlderOrderedPacket` 两个分支与 24 位回绕边界（10 例）
- [x] `SplitPacket`：4 块/2 块/1 块/尾部非对齐（20 bit）/u16 id 回绕/哨兵失败
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2g：分片与有序判定 |
| golden | 新增 `net/split_cases.json`（34 例）→ files=184；`golden_split` 4/4；共 **15** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **87/87**（新增 split 6） |
| 关键发现（golden 锁定） | 分块上限 `maxBlock = mtu - 9 - 23 = mtu - 32`（始终扣最大头）；块数 `(dataLen-1)/maxBlock + 1`；整块 bits=`maxBlock<<3`、尾块 bits=`原bits - i*(maxBlock<<3)`（保留非 8 倍数尾位）；`splitPacketId` 在全部块用完后 +1（0xFFFF→0） |
| confirm | `python tools/golden/verify.py` files=184 |
| 后续 | PORT-NET-019：分片重组（InsertIntoSplitPacketList/BuildPacketFromSplitPacketList）或可靠性状态机 / `RakPeer` 连接状态机；最后阶段 3 UDP 套接字 |
