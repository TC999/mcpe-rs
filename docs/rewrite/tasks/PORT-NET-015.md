---
id: PORT-NET-015
title: "RakNet 协议子集阶段 2d：ReliabilityLayer 消息头线格式（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/reliability.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_reliability.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/reliability_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-014]
equivalence: L0
estimate: 2d
---

## 1. 目标

ADR-002 阶段 2d：移植 `ReliabilityLayer` 内部消息头线格式：
`WriteToBitStreamFromInternalPacket`（ReliabilityLayer.cpp:2489-2556）、
`CreateInternalPacketFromBitStream`（:2561-2685）、`GetMessageHeaderLengthBits` /
`GetMaxMessageHeaderLengthBits`（:2426-2484）。可靠性窗口/ACK/分片重组状态机留后续卡。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 写消息头 | - | InternalPacket | 首字节 `(映射后 reliability<<5) \| (hasSplit<<4)` + 4 pad 位；`dataBitLength` u16 **大端** | L0 |
| 写消息号 | reliability ∈ {2,3,4,6,7} | reliableMessageNumber | 3 字节**小端**（uint24_t） | L0 |
| 写序号 | reliability ∈ {1,4} | sequencingIndex | 3 字节小端（uint24_t） | L0 |
| 写有序字段 | reliability ∈ {1,3,4,7} | orderingIndex + orderingChannel | 3 字节小端 + 1 字节 channel | L0 |
| 写分片字段 | splitPacketCount>0 | - | splitCount u32 **大端** + splitId u16 大端 + splitIndex u32 大端（共 10 字节） | L0 |
| 写数据 | - | data | `BITS_TO_BYTES(dataBitLength) = dataBitLength >> 3` 字节（按位下取整，源行为） | L0 |
| ACK_RECEIPT 折叠 | reliability=5/6/7 | - | 线上 reliability 写为 0/2/3 | L0 |
| 解析 | 足够位数（≥32 bit） | 字节串 | 按同规则读字段；未携带的 msgNum → `0xFFFFFF`；未携带的序号/channel → 0 | L0 |
| 解析校验 | - | - | 剩余 <32 bit / dataBitLength==0 / reliability≥8 / channel≥32 / splitIndex≥splitCount → None | L0 |
| 头长度 | - | - | `8 + 16 + ...`（见源公式）；最大头（RELIABLE_SEQUENCED+split）=184 bit | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.cpp:2489-2556` `WriteToBitStreamFromInternalPacket` 顺序：
  `AlignWriteToByteBoundary`；reliability→tempChar 映射（5→0、6→2、7→3）；
  `WriteBits(&tempChar, 3, true)`；`Write(hasSplitPacket: bool)`；对齐；
  `WriteAlignedVar16(dataBitLength as u16)`；若可靠类 → `Write(uint24_t reliableMessageNumber)`；
  对齐；sequenced 类 → `Write(uint24_t sequencingIndex)`；有序/排序类 → `Write(uint24_t orderingIndex)` +
  `WriteAlignedVar8(orderingChannel)`；分片 → `WriteAlignedVar32(count)` + `WriteAlignedVar16(id)` +
  `WriteAlignedVar32(index)`；`WriteAlignedBytes(data, BITS_TO_BYTES(dataBitLength))`。
- 端序（本构建）：未定义 `__BITSTREAM_NATIVE_END` 且 x86 `DoEndianSwap()==true` →
  `WriteAlignedVar16/32` 走 `ReverseBytes` = **大端**；`uint24_t` 的 `Write/Read`（BitStream.h:1151-1170、
  :1510-1535）显式按主机端序写 3 字节 = **小端**。BitStream.cpp:1021-1100 确认。
- `ReliabilityLayer.cpp:2561-2685` 解析：`GetNumberOfUnreadBits() < sizeof(uint24_t)*8(32)` → 0；
  对齐；`ReadBits(&tempChar, 3)`；`Read(bool hasSplit)`；对齐；`ReadAlignedVar16(s)`；
  可靠类（仅 2/4/3，不包括 ACK_RECEIPT 变体，注释说明不写 ACK_RECEIPT 到对端）→ `Read(uint24_t)`，
  否则 `(MessageNumberType)(const uint32_t)-1`（uint24_t 掩码 → `0xFFFFFF`）；对齐；
  sequenced(1/4) → 读 sequencingIndex；1/4/3/7 → 读 orderingIndex + AlignedVar8 channel，否则 channel=0；
  hasSplit → 读 count/id/index，否则 count=0；校验 `readSuccess==false || dataBitLength==0 ||
  reliability>=NUMBER_OF_RELIABILITIES || orderingChannel>=32 || (hasSplit && splitIndex>=splitCount)`
  → 释放并返回 0；读 `BITS_TO_BYTES(dataBitLength)` 字节数据（源先把末字节清 0）。
- `ReliabilityLayer.cpp:2434-2484` 头长度公式：`8*1 + 8*2`；可靠类（2,4,3,6,7）+24；
  sequenced(1,4)+24；有序/排序类（1,4,3,7）+24+8；split + 32+16+32。
  `GetMaxMessageHeaderLengthBits` 以 `RELIABLE_SEQUENCED`+`splitPacketCount=1` 算 = 184。

## 4. 映射设计

- `crates/mc-net/src/raknet/reliability.rs`（新）：
  - 常量：`UNRELIABLE(0)..RELIABLE_ORDERED_WITH_ACK_RECEIPT(7)`、`NUMBER_OF_RELIABILITIES=8`、
    `NO_MESSAGE_NUMBER=0x00FF_FFFF`；
  - `InternalPacket`（字段 + `Default`）；
  - `get_message_header_length_bits` / `get_max_message_header_length_bits`；
  - `write_to_bit_stream` / `create_internal_packet_from_bit_stream`（内部 3 字节小端 uint24 与
    `write_aligned_var8/16/32` 辅助）。
- golden：`golden_gen.cpp` 新增 `make_reliability_cases()`（11 写 + 11 解析 + 3 失败 = 25 例）+
  `net/reliability_cases.json`；manifest files 180 → **181**。
- 差异：
  - 源解析失败时读入未初始化变量（UB），Rust 返回 `None`；
  - `dataBitLength < 8`（`BITS_TO_BYTES==0`）时源对 `data[-1]` 写入（UB），Rust 返回空数据；
  - `WriteAlignedVar` 源断言对齐未复刻断言（Rust 对齐调用本身幂等）；读失败源忽略返回值，
    Rust 返回 `None`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 写：首字节位布局、BE u16 长度、LE u24 三个序号、BE 分片字段、数据字节、ACK_RECEIPT 折叠
- [x] 解析：字段还原、未携带字段默认值、失败校验（<32bit / 长度 0 / channel≥32 / splitIndex≥count）
- [x] 头长度：各类 reliability 与 split 组合；最大头 184
- [x] 非字节对齐 dataBitLength 的 `>>3` 语义（12 bit → 1 字节）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 关键发现（golden 验证） | 本构建 `WriteAlignedVar16/32` 为**大端**（DoEndianSwap），`uint24_t` 为**小端**；首字节高位为映射后的 reliability + hasSplit 位；数据字节数 = `dataBitLength>>3` |
| golden | `cargo test -p mc-net`：`golden_reliability` **3/3 通过**（write 11 / parse 11 / fail 3）；共 **12** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **67/67**（新增 reliability 6） |
| confirm | `python tools/golden/verify.py` files=181 |
| 后续 | PORT-NET-016：可靠性状态机（reliableMessageNumber 收发窗口、ACK/NACK、分片重组、有序队列）或数据报头（DatagramHeaderFormat） |
