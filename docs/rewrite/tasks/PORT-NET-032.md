---
id: PORT-NET-032
title: "RakNet 协议子集阶段 2u：RakPeer requestedConnectionQueue 重试状态机（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/requested_connection.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_requested_connection.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/requested_connection_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-031]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2u：移植 `RakPeer::RunUpdateCycle` 的 `requestedConnectionQueue` 重试循环
（RakPeer.cpp:5166-5315，忽略 socket 错误/耗时修正/插件回调）：`condition1/condition2` 移除、
`requestsMade`、`nextRequestTime`、`MTUSizeIndex`、`ID_OPEN_CONNECTION_REQUEST_1` 报文构建（含 `PadWithZeroToByteLength`）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 发送尝试 | `nextRequestTime < timeMS` 且非移除条件 | `MTUSizeIndex = requestsMade / (sendConnectionAttemptCount/3)`（>=3 截 2）；`requestsMade++`；`nextRequestTime = timeMS + timeBetween`（u32 回绕）；报文 `ID_OPEN_CONNECTION_REQUEST_1(5) + OFFLINE_MESSAGE_DATA_ID(16) + RAKNET_PROTOCOL_VERSION(5) + 零填充到 mtuSizes[idx]-28`；index++ | L0 |
| 未到期 | `nextRequestTime >= timeMS` | 无动作；index++ | L0 |
| 移除（耗尽） | `requestsMade == sendConnectionAttemptCount+1` | 移除该项（**index 不递增**）；`!cond2 && CONNECT` 时投递 `ID_CONNECTION_ATTEMPT_FAILED`（failed=true） | L0 |
| 移除（未分配地址） | `systemAddress == UNASSIGNED_SYSTEM_ADDRESS` | 移除该项；failed=false | L0 |
| 移除后连续处理 | 多处移除 | 同一次 update 内继续处理移位后的下一项 | L0 |
| 除零保护 | `sendConnectionAttemptCount < 3` | `sendConnectionAttemptCount/3 == 0`，源除零 UB → Rust 跳过（安全差异） | L1 |
| 初始值 | `SendConnectionRequest` | `requestsMade=0`、`nextRequestTime=now` | L0 |
| 报文填充 | `PadWithZeroToByteLength` | 只补到恰好 `mtuSizes[idx]-28` 字节（首 18 字节为头，其余 0） | L0 |

## 3. 源行为笔记

- 常量：`NUM_MTU_SIZES=3`、`mtuSizes={MAXIMUM_MTU_SIZE(1492), 1200, 576}`（RakPeer.cpp:92-96）；`RAKNET_PROTOCOL_VERSION=5`（RakNetVersion.h:8）；`UDP_HEADER_SIZE=28`；`RequestedConnectionStruct::CONNECT=1`（RakPeer.h:798）。
- `RequestedConnectionStruct`（RakPeer.h:778-799）：`nextRequestTime: Time(u64)`、`requestsMade: unsigned char`、`sendConnectionAttemptCount: unsigned`、`timeBetweenSendConnectionAttemptsMS: unsigned`、`actionToTake`。
- `SendConnectionRequest`（:2932-2933、:2985-2986）：`nextRequestTime=GetTimeMS(); requestsMade=0;`。
- `RunUpdateCycle`（:5177-5313）：`while (index < Size())`；`if (rcs->nextRequestTime < timeMS)`：
  `condition1 = rcs->requestsMade == rcs->sendConnectionAttemptCount+1`（u8 提升 unsigned 比较）；`condition2 = rcs->systemAddress == UNASSIGNED_SYSTEM_ADDRESS`；
  任一则 `requestedConnectionQueue.RemoveAtIndex(k)`（移除后不递增 index）、`condition1 && !condition2 && CONNECT` 时 AllocPacket(1)+`ID_CONNECTION_ATTEMPT_FAILED`；
  否则 `MTUSizeIndex = requestsMade / (sendCount/NUM_MTU_SIZES)`（>=NUM_MTU_SIZES 截 2）、`requestsMade++`、`nextRequestTime = timeMS + timeBetween`、
  `BitStream`: `Write((MessageID)ID_OPEN_CONNECTION_REQUEST_1)`（`MessageID=unsigned char`，1 字节）+ `WriteAlignedBytes(OFFLINE_MESSAGE_DATA_ID,16)` + `Write((MessageID)RAKNET_PROTOCOL_VERSION)` + `PadWithZeroToByteLength(mtuSizes[MTUSizeIndex]-UDP_HEADER_SIZE)`，然后 index++；
  未到期则 index++。
- `PadWithZeroToByteLength(bytes)`（BitStream.h:734-745）：当前字节数 < bytes 时对齐字节边界后补零到恰好 bytes 字节。

## 4. 映射设计

- `crates/mc-net/src/raknet/requested_connection.rs`（新）：
  - 常量 `NUM_MTU_SIZES=3`、`MTU_SIZES=[1492,1200,576]`、`UDP_HEADER_SIZE=28`、`REQUESTED_CONNECTION_CONNECT=1`；
  - `RequestedConnectionAttempt { action_to_take, system_address: PeerAddress, next_request_time, requests_made, send_connection_attempt_count, time_between_send_connection_attempts_ms }` + `new_connect(...)`；
  - `RetryAction { SendAttempt { to, packet }, Removed { failed_notify } }`；
  - `RequestedConnectionQueue { attempts }`：`push / run_update_cycle(time_ms) -> Vec<RetryAction>`；
  - `pad_with_zero_to_byte_length`（私有）复刻 `PadWithZeroToByteLength`。
- golden：`golden_gen.cpp` 新增 `make_requested_connection_cases()`（复刻循环；报文用真实 `RakNet::BitStream` 构建），
  操作程序 `push/u/q`；`net/requested_connection_cases.json`（6 组程序）；manifest files 197 → **198**。
- 差异：
  - 源 `SocketLayer::SendTo` 与 socket 错误/耗时 >100ms MTU 回退分支未建模（`SendAttempt` 仅返回报文）；
  - 源 `sendConnectionAttemptCount < NUM_MTU_SIZES` 时除零 UB → Rust 跳过（不递增 index、不发包）；
  - 源互斥锁/`rcs->data`/密码/handshake 字段/插件回调未建模；
  - `requestedConnectionQueueMutex` 线程交织未建模（单线程顺序循环）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 首次尝试报文（1464 字节 = 1492-28；头 18 字节：id/offline/protocol 5；其余零）与 `requestsMade`/`nextRequestTime` 更新
- [x] MTUSizeIndex 随次数切换 1492→1200→576，>=3 截 2；`requestsMade=1` 时仍 mtu 0（count=6 → per=2）
- [x] `requestsMade == sendCount+1` → 移除并 failed_notify（CONNECT）；非 CONNECT 不投递
- [x] UNASSIGNED 地址 → 移除 failed=false；连续移除后同轮继续处理下一项
- [x] 未到期不动作；count<3 除零保护跳过
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2u：requestedConnectionQueue 重试状态机 |
| golden | 新增 `net/requested_connection_cases.json`（6 组程序）→ files=198；`golden_requested_connection` 1/1；共 **29** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **141/141**（新增 requested_connection 3） |
| 关键发现（golden 锁定） | `per = sendCount/3`；count=6 时前两次用 mtu 1492；`requestsMade` 递增后才用新值算 mtu（首次 requestsMade=0 → idx0）；`nextRequestTime = timeMS + timeBetween`（u32 回绕）；`requestsMade == sendCount+1` 才触发耗尽（`==` 而非 `>`）；移除分支不递增 index → 同轮可连续移除多项；UNASSIGNED 地址移除不投递失败包 |
| confirm | `python tools/golden/verify.py` files=198 |
| 后续 | PORT-NET-033：`ProcessOfflineNetworkPacket` 的 OPEN_CONNECTION_REQUEST/REPLY 路由；最后阶段 3 UDP 套接字与主循环 |
