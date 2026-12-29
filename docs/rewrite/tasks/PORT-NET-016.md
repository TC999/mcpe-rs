---
id: PORT-NET-016
title: "RakNet 协议子集阶段 2e：DatagramHeaderFormat + ACK/NAK RangeList（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/datagram.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/src/raknet/reliability.rs
  - crates/mc-net/tests/golden_datagram.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/datagram_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-015]
equivalence: L0
estimate: 2d
---

## 1. 目标

ADR-002 阶段 2e：移植数据报头 `DatagramHeaderFormat`（ReliabilityLayer.cpp:98-215）与
ACK/NAK 列表 `DS_RangeList.h`（`RangeList::Serialize/Deserialize/Insert`，:57-211），
并组合出 `SendACKs` 的 ACK 报文（:3494-3519）与 NAK 报文（:1704-1714）线格式。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 常量 | - | - | `data_header_byte_length=9`、`bit=72`；`uint24_t` 掩码 | L1 |
| 序列化 ACK（无 BAndAS） | - | isACK | 位序列 `1,1,0` + 对齐 → 1 字节 `0xC0`，8 bit | L0 |
| 序列化 ACK（有 BAndAS） | - | AS | 位序列 `1,1,1` + 对齐 + float BE（4B）→ 5 字节 / 40 bit | L0 |
| 序列化 NAK | - | isNAK | 位序列 `1,0,1` → 3 bit | L0 |
| 序列化 Data | - | pair/cont/needs/datagramNumber | `1,0,0,pair,cont,needs` + 对齐 + uint24 LE（3B）→ 32 bit | L0 |
| 反序列化 | - | 上述字节 | 字段还原；isValid 读回 true | L0 |
| RangeList Insert | - | 索引序列 | 与源码一致的合并/扩展/去重（含 24 位回绕边界处理） | L0 |
| RangeList Serialize | - | 区间表、maxBits、clearSerialized | 条目（1 字节 min==max 标志 + min u24 LE + [max u24 LE]）+ 对齐 + count u16 BE；按 `sizeof(range_type)=4` 计入 bitsWritten 与 maxBits 判据 | L0 |
| RangeList Deserialize | - | 字节 | 还原区间；`max<min` → false | L0 |
| ACK 报文 | - | hasBAndAS/AS/numbers/maxBits | 头 + 区间列表；清空已写区间 | L0 |
| NAK 报文 | - | numbers/maxBits | 头 + 区间列表 | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.h:44-50` + `RakNetDefines.h:109-110`：`USE_SLIDING_WINDOW_CONGESTION_CONTROL == 1`
  → `INCLUDE_TIMESTAMP_WITH_DATAGRAMS == 0`（数据报头无时间戳字段）；
  `DatagramSequenceNumberType = RakNet::uint24_t`（CCRakNetSlidingWindow.h:63）。
- `ReliabilityLayer.cpp:98-215` `DatagramHeaderFormat`：`Serialize` 首句 `Write(true)`（写常量，
  不写 `isValid` 字段）；ACK 分支 `Write(true)`、`Write(hasBAndAS)`、
  `AlignWriteToByteBoundary()`（无条件）、条件 `Write(AS)`（float 经 DoEndianSwap → 大端）；
  NAK 分支 `Write(false)`、`Write(true)`；Data 分支 `Write(false)`、`Write(false)`、
  `Write(isPacketPair)`、`Write(isContinuousSend)`、`Write(needsBAndAs)`、对齐、`Write(datagramNumber)`
  （uint24_t → 对齐 + 3 字节小端）。`Deserialize` 按相反顺序；ACK 置 `isNAK=false/isPacketPair=false`。
- `DS_RangeList.h:57-106` `Serialize`：循环每个区间，判据
  `sizeof(unsigned short)*8 + bitsWritten + sizeof(range_type)*8*2 + 1 > maxBits` 才 break；
  条目：`Write(minEqualsMax)`（unsigned char 8 位）+ `Write(minIndex)` + 若 `min!=max` `Write(maxIndex)`；
  `bitsWritten += sizeof(range_type)*8 + 8`（+ 32 若 min!=max）；之后主位流对齐、写 `countWritten`
  （unsigned short，大端），`bitsWritten += 16`，再写临时位流；`clearSerialized` 时移除已写区间。
  **注意 `sizeof(range_type)` = 4（uint24_t 结构含 uint32_t val），而线上只写 3 字节** →
  `bitsWritten` 比实际字节数多（golden 锁定）。
- `DS_RangeList.h:107-137` `Deserialize`：清空，对齐，读 count（u16），每项读 `maxEqualToMin`（u8）、
  min（uint24_t）、若未相等读 max（uint24_t）且 `max<min` → false。
- `:151-211` `Insert`：按 minIndex 有序表查找插入点；与相邻区间合并/扩展（
  `min-1`、`max+1` 判定用 uint24_t 的 24 位回绕算术）。
- `ReliabilityLayer.cpp:3486-3521` `SendACKs`：`DatagramHeaderFormat{isACK=true,isNAK=false,
  isPacketPair=false, hasBAndAS, AS}` + `acknowlegements.Serialize(maxDatagramPayload, true)`；
  NAK（:1704-1714）：`isNAK=true,isACK=false,isPacketPair=false` + `NAKs.Serialize(..., true)`。

## 4. 映射设计

- `crates/mc-net/src/raknet/datagram.rs`（新）：
  - `DatagramHeaderFormat`（`Default`、`data_header_byte_length/bit_length`、`serialize`、`deserialize`）；
  - `RangeList`（`ranges: Vec<(u32,u32)>`、`insert`、`size`、`range_sum`、`serialize`、`deserialize`）；
  - `serialize_ack` / `serialize_nak` / `parse_ack` / `parse_nak`；`UINT24_MASK`。
- `reliability.rs`：`write_u24_le` / `read_u24_le` 提升为 `pub(crate)` 供复用。
- golden：`golden_gen.cpp` 引入真实头文件 `DS_RangeList.h` 的
  `DataStructures::RangeList<RakNet::uint24_t>` 做 ACK/NAK/RangeList 用例，
  `DatagramHeaderFormat` 复刻（定义在 .cpp 无法单独链接）；`net/datagram_cases.json`（25 例）；
  manifest files 181 → **182**。
- 差异：
  - 源 `RangeList::Insert` 的 `uint24_t` 回绕语义已在 Rust 用 24 位掩码复现（golden 覆盖常规合并，
    极端回绕边界靠单元测试）；
  - 源 `Deserialize` 失败时可能留下部分区间（Rust 同样在失败前已推入部分项——保留源顺序）；
  - 源断言（对齐/计数）未复刻。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] DHF ACK/NAK/Data 三种序列化与反序列化（位精确）
- [x] RangeList Insert 合并/扩展（含合并左右邻、边界延伸）
- [x] RangeList Serialize（条目编码、count、maxBits 截断、clearSerialized）与 Deserialize（含 max<min 失败）
- [x] ACK/NAK 组合报文与 `parse_ack`/`parse_nak` 往返
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2e：`DatagramHeaderFormat` + `RangeList` + ACK/NAK 报文 |
| 关键发现（golden 锁定） | `INCLUDE_TIMESTAMP_WITH_DATAGRAMS==0`（滑动窗口 CC 模式）；ACK 分支**无条件**对齐到字节（无 BAndAS 也占 1 字节 0xC0）；`RangeList::Serialize` 的 `bitsWritten` 按 `sizeof(uint24_t)=4` 计数（线上 3 字节）→ 返回值/截断判据比字节数多；ACK 组合：头 8 bit + count 16 bit + 条目 7 或 4 字节 |
| golden | 新增 `net/datagram_cases.json`（dhf_serialize 6 / dhf_parse 6 / rangelist_build 6 / rangelist_parse 2 / ack_block 3 / nak_block 2 = 25 例）；`golden_datagram` 4/4；共 **13** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **74/74**（新增 datagram 7） |
| confirm | `python tools/golden/verify.py` files=182 |
| 后续 | PORT-NET-017：可靠性状态机（receive window / resend queue / split 重组 / ordered queue）或 `RakPeer` 连接状态机 |
