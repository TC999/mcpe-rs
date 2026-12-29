---
id: PORT-NET-020
title: "RakNet 协议子集阶段 2i：ReliabilityLayer 发送侧状态（写索引 + 堆权重，M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/send_state.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_send_state.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/send_state_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-015]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2i：移植 `ReliabilityLayer` 发送侧状态子集：
`Send` 对 `orderedWriteIndex` / `sequencedWriteIndex` 的赋值与参数修正（ReliabilityLayer.cpp:1460-1467、
:1528-1560），以及 `outgoingPacketBuffer`（`DS_Heap.h` 最小堆）与 `InitHeapWeights` /
`GetNextWeight`（:3793-3816）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 参数修正 | - | reliability/orderingChannel | `reliability > 7 → RELIABLE(2)`；`orderingChannel >= 32 → 0` | L0 |
| sequenced 写索引 | - | RELIABLE_SEQUENCED / UNRELIABLE_SEQUENCED | `orderingIndex = orderedWriteIndex[ch]`（**不递增**）；`sequencingIndex = sequencedWriteIndex[ch]++`（24 位回绕） | L0 |
| ordered 写索引 | - | RELIABLE_ORDERED / _WITH_ACK_RECEIPT | `orderingIndex = orderedWriteIndex[ch]++`；`sequencedWriteIndex[ch] = 0`；无 sequencingIndex 赋值 | L0 |
| 其他 reliability | - | - | 三个字段均不赋值 | L0 |
| 堆空取权重 | 堆空 | priority | 返回 `nextWeights[p]`，随后 `InitHeapWeights()` 重置数组（返回的是**重置前**的值） | L0 |
| 堆非空取权重 | 堆非空 | priority | `next=nextWeights[p]`；`min = peekWeight - (1<<peekPL)*peekPL + peekPL`（u64 回绕）；若 `next<min` → `next=min+(1<<p)*p+p`；`nextWeights[p]=next+(1<<p)*(p+1)+p`；返回 next | L0 |
| 堆 Push | - | weight/priority | 二叉最小堆，父 > 子才交换（等值不换 → 先入在顶） | L0 |
| 堆 Peek | - | - | 顶层 (weight, priority)；空 → None | L0 |
| 堆 Pop | - | - | 源 `DS_Heap::Pop`：末元素上移，按较小孩子下沉（`currentWeight` 为被下沉元素的权重） | L0 |
| 初始权重 | - | - | `(1<<p)*p+p`（0, 3, 10, 27） | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.cpp:1460-1467` `Send`：`if (reliability > RELIABLE_ORDERED_WITH_ACK_RECEIPT || reliability < 0)
  reliability = RELIABLE;`（`PacketReliability` 为枚举 int，`<0` 不在 u8 模型内）；
  `if (priority > NUMBER_OF_PRIORITIES || priority < 0) priority = HIGH_PRIORITY;`（priority 未建模，差异登记）；
  `if (orderingChannel >= NUMBER_OF_ORDERED_STREAMS) orderingChannel = 0;`
- `:1528-1560` 索引赋值（`NUMBER_OF_ORDERED_STREAMS = 32`，`OrderingIndexType = uint24_t`）：
  `RELIABLE_SEQUENCED || UNRELIABLE_SEQUENCED` → `orderingChannel=ch;
  orderingIndex = orderedWriteIndex[ch]; sequencingIndex = sequencedWriteIndex[ch]++;`；
  `RELIABLE_ORDERED || RELIABLE_ORDERED_WITH_ACK_RECEIPT` → `orderingChannel=ch;
  orderingIndex = orderedWriteIndex[ch]++; sequencedWriteIndex[ch] = 0;`。
- `ReliabilityLayer.h:62` `typedef uint64_t reliabilityHeapWeightType;`；`:402`
  `DataStructures::Heap<reliabilityHeapWeightType, InternalPacket*, false> outgoingPacketBuffer;`；
  `:403` `outgoingPacketBufferNextWeights[NUMBER_OF_PRIORITIES]`。
- `:3793-3797` `InitHeapWeights`：`(1<<p)*p + p`；`:3799-3816` `GetNextWeight`：
  `next = nextWeights[p]`；堆非空 → `peekPL = Peek()->priority; weight = PeekWeight();
  min = weight - (1<<peekPL)*peekPL + peekPL; if (next<min) next = min + (1<<p)*p+p;
  nextWeights[p] = next + (1<<p)*(p+1) + p;`；堆空 → `InitHeapWeights();`（返回旧 next）。
- `DS_Heap.h:61-231`（`isMaxHeap=false` 最小堆）：Push（父 > 新权重才交换）、Pop（末元素上移，
  仅有一个孩子时比较；两孩子时 `child >= currentWeight` 都不动，否则与较小孩子交换，`currentWeight`
  保持被下沉元素权重不变）、LeftChild=i*2+1 / RightChild=i*2+2 / Parent=(i-1)/2（:263-280）。

## 4. 映射设计

- `crates/mc-net/src/raknet/send_state.rs`（新）：
  - `NUMBER_OF_ORDERED_STREAMS=32`、`NUMBER_OF_PRIORITIES=4`；
  - `OrderingWriteState`（`new/assign/ordered_write_index/sequenced_write_index`）、
    `SendWriteIndices { sets_ordering_channel, ordering_index: Option<u32>, sequencing_index: Option<u32> }`；
  - `OutgoingPacketBuffer`（`new/init_heap_weights/get_next_weight/push/pop/peek_weight/peek_priority/
    len/is_empty/clear`），内部 `Vec<(u64,u8)>` 最小堆复刻 DS_Heap 的 push/pop 交换规则。
- golden：`golden_gen.cpp` 引入真实 `DS_Heap.h` 的
  `DataStructures::Heap<unsigned long long, unsigned int, false>` 做堆，复刻写索引与权重分配；
  操作程序 `o/q/g/gp/pp/k/po/z`；`net/send_state_cases.json`（7 组程序）；manifest files 185 → **186**。
- 差异：
  - `priority` 字段不在 `InternalPacket` 模型内（堆内以 `(weight, priority)` 表示）；
  - `Send` 的 `priority` 修正未建模（优先级常量未在本卡引入）；
  - 源 `nextWeights` 在堆空时返回**旧值**再重置 → golden 已锁定该行为（Rust 一致）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] sequenced/ordered 写索引分配（金查含 channel 32 修正、reliability 9→2）
- [x] 堆空时 GetNextWeight 返回并重置（含第二次调用仍为基值）
- [x] 堆 push（等值不换 → 先入在顶）、peek、pop 顺序
- [x] GetNextWeight 的 min 计算（含 peek priority 非 0、u64 回绕差值）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2i：发送侧写索引 + 堆权重 |
| golden | 新增 `net/send_state_cases.json`（7 组程序）→ files=186；`golden_send_state` 1/1；共 **17** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **95/95**（新增 send_state 4） |
| 关键发现（golden 锁定） | sequenced 不改 `orderedWriteIndex`；ordered 递增 `orderedWriteIndex` 并清 `sequencedWriteIndex[ch]`；堆空时 `GetNextWeight` 返回**重置前**的 next；`min = weight - (1<<peekPL)*peekPL + peekPL` 为 u64 回绕（peek priority>0 且 weight 小时得大数）；等权堆元素先入在顶（push 等值不交换） |
| confirm | `python tools/golden/verify.py` files=186 |
| 后续 | PORT-NET-021：可靠性接收状态（ordered 队列 / resend list / receive window）或 `RakPeer` 连接状态机；最后阶段 3 UDP 套接字与主循环 |
