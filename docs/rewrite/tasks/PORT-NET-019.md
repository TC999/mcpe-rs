---
id: PORT-NET-019
title: "RakNet 协议子集阶段 2h：ReliabilityLayer 分片重组（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/split.rs
  - crates/mc-net/tests/golden_reassembly.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/reassembly_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-018]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2h：移植 `ReliabilityLayer` 分片重组（`PREALLOCATE_LARGE_MESSAGES==0`，
RakNetDefines.h:115-116）：`InsertIntoSplitPacketList`（:2915-3050）与
`BuildPacketFromSplitPacketList`（:3057-3094、:3096-3124）以及 `CreateInternalPacketCopy`（:3159-3192）
在重组中的字段行为。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 插入分片 | 无通道 | splitPacketId/index/count/bits/data/time | 新建通道（按 id 有序）；`lastUpdateTime=time`；index==0 时记 `firstPacket`；包加入 `splitPacketList` | L0 |
| 通道有序 | 多通道 | 插入顺序任意 | 通道按 splitPacketId 升序 | L0 |
| 未收齐构建 | list.len != list[0].splitPacketCount | build(id) | `None`；通道保留 | L0 |
| 收齐构建 | list.len == count | build(id) | 重组：`dataBitLength=Σ分片bits`；`partLen=BITS_TO_BYTES(firstPacket->bits)`；每片写 `data + index*partLen`（长度 `bits>>3`）；返回复制 list[0] 的 reliability/序号/通道的包；通道移除 | L0 |
| 重复索引 | 同 index 两片 | build | 后者覆盖前者对应区间（源无重复检查） | L0 |
| 缺 firstPacket | 收齐但无 index 0 | build | 源空指针 UB → Rust None | L0（安全差异） |
| 索引越界 | index*partLen+len > 总字节 | build | 源越界写 UB → Rust None | L0（安全差异） |
| 通道不存在 | - | build | 源越界 → Rust None | L1 |

## 3. 源行为笔记

- `ReliabilityLayer.h:65-83` `SplitPacketChannel`（非预分配）：`lastUpdateTime`、
  `List<InternalPacket*> splitPacketList`、`InternalPacket *firstPacket`。
- `ReliabilityLayer.cpp:2915-3050` `InsertIntoSplitPacketList`：
  `GetIndexFromKey(splitPacketId)` 找通道，不存在则新建（`newChannel->firstPacket=0`；
  `splitPacketList.Preallocate(count)` 只是预留）；随后
  `splitPacketChannelList[index]->splitPacketList.Insert(internalPacket)`、
  `lastUpdateTime=time`；`if (splitPacketIndex==0) firstPacket=internalPacket`；
  进度通知分支（`splitMessageProgressInterval`）在本工程恒 0（RakPeer.cpp:228，无调用者）→ 不执行。
- `:3057-3094` `BuildPacketFromSplitPacketList(channel, time)`（非预分配）：
  `internalPacket = CreateInternalPacketCopy(list[0], 0, 0, time)`；`dataBitLength=0` 后逐片累加；
  `splitPacketPartLength=BITS_TO_BYTES(firstPacket->dataBitLength)`；
  `data = rakMalloc(BITS_TO_BYTES(totalBits))`；每片
  `memcpy(data + splitPacketIndex*partLen, part.data, BITS_TO_BYTES(part.dataBitLength))`；
  释放分片并删除通道，返回新包。
- `:3096-3124` 六参重载：`GetIndexFromKey(splitPacketId)` → 若
  `splitPacketList.Size()==splitPacketList[0]->splitPacketCount` → SendACKs、构建、`RemoveAtIndex(i)`、
  返回 internalPacket；否则返回 0（通道保留）。
- `:3159-3192` `CreateInternalPacketCopy`（非预分配分支不复制 split* 字段；池分配时
  `splitPacketCount=0`、`reliableMessageNumber=-1` 等）：仅当 `dataByteLength>0` 分配/复制数据；
  `dataBitLength=dataByteLength<<3`；复制 orderingIndex/sequencingIndex/orderingChannel/
  reliableMessageNumber/priority/reliability。

## 4. 映射设计

- `crates/mc-net/src/raknet/split.rs` 追加：
  - `SplitPacketChannel { last_update_time, split_packet_list: Vec<InternalPacket>, first_packet: Option<InternalPacket> }`；
  - `SplitPacketReassembler { channels: Vec<(u16, SplitPacketChannel)> }`（按 id 升序，二叉查找；
    源有序列表比较器读 `list[0]->splitPacketId`，Rust 直接以 id 为键，差异登记）；
  - `insert_packet(packet, time)`（对应 `InsertIntoSplitPacketList`，进度通知未建模）、
    `build_packet(id, time) -> Option<InternalPacket>`（对应六参重载）、
    `build_from_channel(channel, time)`（对应 `BuildPacketFromSplitPacketList(channel)`，私有的纯计算）、
    `channel_count()` / `channel_ids()`。
- golden：`golden_gen.cpp` 新增 `make_reassembly_cases()`（复刻，map 按 id 有序），操作程序
  `r`（插入分片）/ `b`（构建，输出 OK 字段或 NONE）/ `c`（通道列表）；
  `net/reassembly_cases.json`（5 组程序）；manifest files 184 → **185**。
- 差异：
  - 源缺 `firstPacket` 空指针解引用、索引越界写、通道不存在越界 → Rust 均返回 `None`；
  - 进度通知（`ID_DOWNLOAD_PROGRESS`）恒不触发（interval 恒 0），未建模；
  - 源在非预分配分支用 `List` 追加（无去重、无排序）；Rust `Vec::push` 一致；重组时按 `splitPacketIndex`
    写入偏移（后到覆盖先到），golden 锁定；
  - 内存池/释放/优先级/创建时间字段不在 InternalPacket 模型中。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 乱序分片重组还原原数据（4 块 → 原 30 字节）
- [x] 未收齐返回 None 且通道保留；收齐后移除通道
- [x] 多通道交错 + 通道按 id 有序 + 逐个完成
- [x] 重复 index 覆盖语义（golden 锁定）
- [x] 缺 firstPacket / 索引越界安全返回 None
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2h：分片重组（非预分配分支） |
| golden | 新增 `net/reassembly_cases.json`（5 组程序）→ files=185；`golden_reassembly` 1/1；共 **16** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **91/91**（新增 reassembly 4） |
| 关键发现（golden 锁定） | 分片按 `firstPacket.dataBitLength>>3` 为步长写入 `index*partLen`；`dataBitLength` 为分片 bits 之和；重复 index 后写覆盖前写（不检测重复）；收齐判定是 `list.len == list[0].splitPacketCount`；构建后通道移除；通道按 splitPacketId 有序 |
| confirm | `python tools/golden/verify.py` files=185 |
| 后续 | PORT-NET-020：可靠性状态机（receive window / resend queue / ordered queue）或 `RakPeer` 连接状态机；最后阶段 3 UDP 套接字与主循环 |
