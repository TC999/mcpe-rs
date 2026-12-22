---
id: PORT-NET-017
title: "RakNet 协议子集阶段 2f：CCRakNetSlidingWindow 拥塞控制（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/congestion.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_congestion.rs
  - cpp/tools/golden/golden_gen.cpp
  - cpp/tools/golden/CMakeLists.txt
  - tests/golden/net/congestion_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-016]
equivalence: L0
estimate: 2d
---

## 1. 目标

ADR-002 阶段 2f：移植本构建实际启用的拥塞控制实现
`USE_SLIDING_WINDOW_CONGESTION_CONTROL == 1`（RakNetDefines.h:109-110）→
`CCRakNetSlidingWindow`（cpp/handheld/src/raknet/CCRakNetSlidingWindow.{h,cpp}，299 行）：
慢启动/拥塞避免 cwnd 状态机、ACK/NAK 处理、RTO/RTT、24 位序号回绕比较。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| `init` | - | payload | `RTT=-1`、`cwnd=payload`、`ssThresh=0`、序号/expected=0、flags false | L0 |
| `get_transmission_bandwidth` | - | unack/cont | 置 `_isContinuousSend`；`unack<=cwnd` → `(int)(cwnd-unack)`，否则 0 | L0 |
| `get_retransmission_bandwidth` | - | unack | 恒返回 unack | L0 |
| `should_send_acks` | - | curTime | RTT 未设（rto==(CCTimeType)UNSET）→ true；否则 `cur >= oldestUnsentAck+SYN(10000)` | L0 |
| `get_and_increment_next_datagram_sequence_number` | - | - | 返回当前，随后 +1（uint24 回绕） | L0 |
| `on_got_packet` | - | ds/cur | `oldestUnsentAck==0` 时设 cur；等于 expected → skipped=0 并推进；`GreaterThan(ds, expected)` → skipped=差值（>1000 截 1000，>50000 返回 false 不截断）并推进；否则 0 | L0 |
| `on_resend` | - | - | `isContinuousSend && !backoff && cwnd>MTU*2` → `ssThresh=cwnd/2`（下限 MTU）、`cwnd=MTU`、`backoff=true` | L0 |
| `on_ack` | - | rtt/cont/seq | `RTT=rtt`；非连续发送直接返回；新周期（`GreaterThan(seq, nextCCB)`）→ `nextCCB=nextDatagramSeq` 清 backoff/speedup；慢启动（`cwnd<=ssThresh \|\| ssThresh==0`）且 `cwnd<1e7` → `cwnd*=2`，若超过 ssThresh（非 0）→ 截到 ssThresh 再 `+=MTU*MTU/cwnd`；否则新周期 → `+=MTU*MTU/cwnd` | L0 |
| `on_nak` / `on_duplicate_ack` | - | - | 调 `on_resend` | L0 |
| `on_send_ack` | - | - | `oldestUnsentAck=0` | L0 |
| `on_send_ack_get_b_and_as` | - | - | `*hasBAndAS=false`（B/AS 不改） | L0 |
| `get_rto_for_retransmission` | - | - | RTT 未设 → 2000000；`RTT*3` 截 [100000, 2000000]；否则 `(CCTimeType)RTT*3` | L0 |
| `get_rtt` | - | - | 未设 → 0.0，否则 RTT | L0 |
| `greater_than` / `less_than` | - | a,b | 24 位回绕比较（halfSpan = 0x7FFFFF） | L0 |
| `get_is_in_slow_start` | - | - | `cwnd <= ssThresh \|\| ssThresh == 0` | L0 |

## 3. 源行为笔记

- `CCRakNetSlidingWindow.h:43` `CC_TIME_TYPE_BYTES=8` → `CCTimeType = TimeUS = uint64`；
  `SYN = 10000`（:10）；`DatagramSequenceNumberType = RakNet::uint24_t`。
- `Init`（:33-47）；`Update`/`GetTransmissionBandwidth`/`GetRetransmissionBandwidth`/`ShouldSendACKs`（:49-90）；
  序号读写（:92-102）；`OnSendBytes`/`OnGotPacketPair` 空实现（:104-115）；
  `OnGotPacket`（:117-150）；`OnResend`（:152-166）；`OnNAK`（:168-173）；`OnAck`（:175-222）；
  `OnDuplicateAck`（:224-229）；`OnSendAckGetBAndAS`（:231-238）；`OnSendAck`（:240-246）；
  `OnSendNACK`（:248-253）；`GetRTOForRetransmission`（:255-275，`CC_TIME_TYPE_BYTES==8`：max=2000000、
  min=100000）；`SetMTU/GetMTU`（:277-285）；`GetLocalReceiveRate`（:287-292，恒 0）；
  `GetRTT`（:294-299）；`GetIsInSlowStart`；`GetCWNDLimit` 恒 0；
  `GreaterThan`（`b!=a && b-a>halfSpan`）、`LessThan`（`b!=a && b-a<halfSpan`）；
  `GetBytesPerSecondLimitByCongestionControl` 恒 0；`GetSenderRTOForACK`；`IsInSlowStart`。
- `on_got_packet` 里 `(void) curTime;` 之后仍用 `curTime` 设 `oldestUnsentAck`（源码如此）。

## 4. 映射设计

- `crates/mc-net/src/raknet/congestion.rs`（新）：
  `CCRakNetSlidingWindow`（`Default/new/init/update/get_retransmission_bandwidth/
  get_transmission_bandwidth/should_send_acks/get_next_datagram_sequence_number/
  get_and_increment_next_datagram_sequence_number/on_send_bytes/on_got_packet_pair/on_got_packet/
  on_resend/on_nak/on_ack/on_duplicate_ack/on_send_ack_get_b_and_as/on_send_ack/on_send_nack/
  get_rto_for_retransmission/set_mtu/get_mtu/get_local_receive_rate/get_rtt/
  get_is_in_slow_start/get_cwnd_limit/greater_than/less_than/
  get_bytes_per_second_limit_by_congestion_control/get_sender_rto_for_ack/
  get_local_send_rate/get_link_capacity_bytes_per_second/get_remove_receive_rate/
  get_estimated_bandwidth`）。
- golden：`golden_gen.cpp` 链接真实 `CCRakNetSlidingWindow.cpp`（CMakeLists 加源），
  以操作程序（`i/u/tb/rb/sa/n/inc/gp/rs/nk/da/ack/ga/sack/snack/rto/rtt/mtu/smtu/sst/gt/lt/lrr`）
  驱动真实类并记录输出；`net/congestion_cases.json`（6 组程序）；manifest files 182 → **183**。
- 差异：
  - C++ 默认构造不初始化字段（源 :24-26）；Rust `new` 给零值（使用前须 `init`）；
  - `(CCTimeType) UNUSET_TIME_US`（double -1 → uint64）在 C++ 为实现定义行为；Rust 用常量
    `u64::MAX` 表示（只用于 `rto == ...` 等值比较，可观测等价）；
  - `cwnd` 为 double，Rust 同样用 f64 保持逐位一致（golden 验证）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] init/带宽/序号/RTO/RTT 基本行为
- [x] 慢启动、退避（on_resend）、拥塞避免的 cwnd 轨迹（golden 程序 2/6 锁定）
- [x] on_got_packet 的 skipped 逻辑与 >1000/>50000 边界
- [x] should_send_acks 的 RTT 未设/已设路径与 oldestUnsentAck 重置
- [x] 24 位回绕比较 greater_than/less_than
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2f：滑动窗口拥塞控制（本构建实际启用的 CC 实现） |
| golden | 新增 `net/congestion_cases.json`（6 组操作程序，由真实 `CCRakNetSlidingWindow.cpp` 执行）→ files=183；`golden_congestion` 1/1；共 **14** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **81/81**（新增 congestion 7） |
| 关键发现（golden 锁定） | cwnd 为 double 且按慢启动/截断/拥塞避免逐位一致；`should_send_acks` 在 RTT 未设时恒 true；`on_got_packet` 的 skipped 在 >50000 时返回 false 并保留原始差值（不截断）；`on_resend` 每周期只退避一次 |
| confirm | `python tools/golden/verify.py` files=183 |
| 后续 | PORT-NET-018：可靠性状态机（receive window / resend queue / split 重组 / ordered queue）或 `RakPeer` 连接状态机；最后阶段 3 UDP 套接字与主循环 |
