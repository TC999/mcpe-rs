---
id: PORT-NET-021
title: "RakNet 协议子集阶段 2j：ReliabilityLayer 可靠消息号接收窗口（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/receive_window.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_receive_window.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/receive_window_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-015, PORT-NET-018]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2j：移植 `HandleSocketReceiveFromConnectedPlayer` 中可靠消息号接收窗口
`hasReceivedPacketQueue` / `receivedPacketsBaseIndex` 逻辑（ReliabilityLayer.cpp:894-1017）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 惰性重置 | `resetReceivedPackets=true` | 任意包 | 先清队列、`baseIndex=0`、清标志 | L0 |
| corrupt channel | reliability ∈ {RELIABLE_SEQUENCED, UNRELIABLE_SEQUENCED, RELIABLE_ORDERED} | channel >= 32 | InvalidOrderingChannel（源 OnReliabilityLayerPacketError 后丢弃） | L0 |
| 期望包 | 可靠类 | `holeCount == 0` | 队列非空先 pop 队首；`baseIndex++`（24 位回绕）；随后排出队首连续 `false` 并推进 | L0 |
| 重复/过旧 | 可靠类 | `holeCount > 0x7FFFFF` | Duplicate（忽略/释放） | L0 |
| 队列内乱序 | 可靠类 | `holeCount < queue.size()` | `queue[hole]==true` → 置 false 填洞；否则 Duplicate | L0 |
| 队列外乱序 | 可靠类 | `holeCount >= queue.size()` | `hole > 1000000` → HoleCountTooHigh；否则补 `true` 洞直到 size==hole 再压 `false` | L0 |
| 排空 | - | 队首为 false | 连续 pop 并 `baseIndex++` | L0 |
| 非可靠类 | UNRELIABLE / UNRELIABLE_SEQUENCED 等 | - | 不影响窗口（除 sequencing 通道检查） | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.h:463-474`：`receivedPacketsBaseIndex`（uint24）+ `hasReceivedPacketQueue`（bool 队列）；
  `receivedPacketsBaseIndex` 是正在期待的包号，其下都已收到，其上存于队列。
- `ReliabilityLayer.cpp:894-901`：`resetReceivedPackets` 为 true 时
  `hasReceivedPacketQueue.ClearAndForceAllocation(DEFAULT_SIZE)`、`baseIndex=0`、清标志。
- `:903-921`：`RELIABLE_SEQUENCED / UNRELIABLE_SEQUENCED / RELIABLE_ORDERED` 且
  `orderingChannel >= NUMBER_OF_ORDERED_STREAMS(32)` → 回调 OnReliabilityLayerPacketError、
  计入 ignored 指标、释放包并跳过本包。
- `:925-1012`：仅 `RELIABLE / RELIABLE_SEQUENCED / RELIABLE_ORDERED` 进入窗口：
  `holeCount = (uint24)(reliableMessageNumber - baseIndex)`；`typeRange = 0xFFFFFF`；
  `hole==0` → 队列非空 pop 队首、`++baseIndex`；
  `hole > typeRange/2 (0x7FFFFF)` → duplicate 忽略；
  `(uint)hole < queue.Size()` → `queue[hole] != false` 则置 false（填洞）否则 duplicate；
  else（`hole >= queue.Size()`）→ `hole > 1000000` → 错误忽略；否则
  `while ((uint)hole > queue.Size()) push(true); push(false);`；
  最后 `while (queue.Size()>0 && queue.Peek()==false) { Pop(); ++baseIndex; }`。
- `:1014-1017` 队列容量压缩（AllocationSize > 3*Size 时 Compress）是内存优化，不影响逻辑值。

## 4. 映射设计

- `crates/mc-net/src/raknet/receive_window.rs`（新）：
  - `ReceiveWindowResult { Accepted, Duplicate, InvalidOrderingChannel, HoleCountTooHigh }`；
  - `ReceivedPacketWindow { queue: VecDeque<bool>, received_packets_base_index: u32, reset_received_packets: bool }`；
  - `new / received_packets_base_index / queue_len / queue_snapshot / request_reset / process_packet`。
- golden：`golden_gen.cpp` 新增 `make_receive_window_cases()`（复刻，base 用真实 `RakNet::uint24_t`，
  队列用 `std::deque<unsigned char>`），操作程序 `p`（处理包，输出 code + base hex + 队列位串）/ `q` / `r`；
  `net/receive_window_cases.json`（7 组程序）；manifest files 186 → **187**。
- 差异：
  - 源 `goto CONTINUE_SOCKET_DATA_PARSE_LOOP`（丢弃/忽略）→ Rust 返回枚举结果，调用方据此丢包；
  - 源对 duplicate 计入 bpsMetrics 并释放内存池 → Rust 仅返回 `Duplicate`；
  - `receivePacketCount`（回调参数递增）与队列 Compress 未建模；
  - `hasReceivedPacketQueue` 类型为 `Queue<bool>`（`operator[]` 读写）→ Rust `VecDeque<bool>` 等价。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 顺序包推进 baseIndex（24 位回绕）
- [x] 乱序补洞（队列位串 golden 锁定）
- [x] 重复/过旧（hole > 半域）与队列内重复
- [x] `hole > 1000000` 错误、corrupt orderingChannel、非可靠类不影响窗口
- [x] `resetReceivedPackets` 惰性重置
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2j：可靠消息号接收窗口 |
| golden | 新增 `net/receive_window_cases.json`（7 组程序）→ files=187；`golden_receive_window` 1/1；共 **18** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **100/100**（新增 receive_window 5） |
| 关键发现（golden 锁定） | `holeCount==0` 分支会先 pop 队首（若有）再 baseIndex++；队列位串编码 1=缺失/0=收到；队首为 0 时连续排空并推进 baseIndex；`hole > 0x7FFFFF` 即判重复（24 位半域比较）；`hole > 1000000` 拒绝且不改队列；corrupt channel 仅对 SEQUENCED/ORDERED 类生效 |
| confirm | `python tools/golden/verify.py` files=187 |
| 后续 | PORT-NET-022：ordered/sequenced 接收队列（orderedReadIndex / orderingList / highestSequencedReadIndex）或 `RakPeer` 连接状态机；最后阶段 3 UDP 套接字与主循环 |
