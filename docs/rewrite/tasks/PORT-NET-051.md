---
id: PORT-NET-051
title: "阶段 3 接线：AckTimeout / IsDeadConnection 检测（timeLastDatagramArrived 跟踪 + ID_CONNECTION_LOST，M5，L1 单元测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
depends_on: [PORT-NET-044, PORT-NET-046]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：实现源 `ReliabilityLayer::AckTimeout`（ReliabilityLayer.cpp:3225-3230）与 `IsDeadConnection` 的
触发条件（:1679-1692：`messagesInResendBuffer != 0 && AckTimeout(time)`），配合每 remote 的
`timeLastDatagramArrived` 跟踪，使 `RunUpdateCycle` 失败分支在可靠消息长时间未收到 ACK/数据报时
投递 `ID_CONNECTION_LOST` 并关闭连接。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 时间跟踪 | 收到合法数据报头（`HandleSocketReceiveFromConnectedPlayer` 开头） | `state.time_last_datagram_arrived = now_ms`（源 :644 `timeLastDatagramArrived=RakNet::GetTimeMS()`）；state 首次创建时初值 = now（源 Reset） | L1 |
| AckTimeout | `(last - cur) > 10000 && (cur - last) > timeoutTime`（u32 回绕算术，逐字复刻） | `ack_timeout(last, cur, timeout)` 判真 | L1 |
| IsDeadConnection 条件 | `pending.len() != 0`（messagesInResendBuffer）且 `ack_timeout` | RunUpdateCycle 失败分支（:5360-5407）：CONNECTED → 投递 `ID_CONNECTION_LOST`（guid=remote guid）→ 关闭连接（槽位释放 + 状态移除） | L1 |
| pending 为空 | 同上但 pending 空 | 不判定死连接（无事件、槽位保持） | L1 |
| 最近有数据报 | `cur - last <= timeoutTime` | 不判定死连接 | L1 |
| 握手超时 | 已有条件（`HANDSHAKE_TIMEOUT_MS`） | 保留；与 dead 条件共用失败分支的事件选择与关闭逻辑 | L1 |
| 既有行为 | 心跳/ping 调度/握手/分片/多消息打包/端到端测试 | 保持通过 | L1 |

## 3. 源行为笔记

- `ReliabilityLayer::Update` 死连接判定（ReliabilityLayer.cpp:1679-1692）：
  `if (statistics.messagesInResendBuffer!=0 && AckTimeout(time)) { deadConnection = true; return; }`
- `ReliabilityLayer::AckTimeout(curTime)`（:3225-3230）：
  `return (timeLastDatagramArrived-curTime)>10000 && curTime-timeLastDatagramArrived>timeoutTime;`（`RakNet::TimeMS` u32）。
- `timeLastDatagramArrived` 更新点：`Reset()`（:403 = `RakNet::GetTimeMS()`）、`HandleSocketReceiveFromConnectedPlayer`（:644）。
- `RunUpdateCycle` 失败分支（RakPeer.cpp:5360-5407）：`IsDeadConnection()` 等条件 → 按 mode 投递事件
  （CONNECTED → `ID_CONNECTION_LOST`，:5386-5387）→ `CloseConnectionInternal`。
- `timeoutTime` 默认 10000（:298-300：`#ifdef _DEBUG 30000 else 10000`；本卡不区分）。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`：
  - `RemoteReliability` 新增 `time_last_datagram_arrived: u32`；`new(now_ms)` 设初值；`remote_state_mut(addr, now_ms)` 传递 now；
    `send_internal` / `handle_connected_datagram` 的创建处传 now（`_now_ms` 改回 `now_ms`）；
  - `handle_connected_datagram` 解析头部后：`state.time_last_datagram_arrived = now_ms;`（在 ACK/NAK/数据分支之前）；
  - 新增 `fn ack_timeout(time_last_datagram_arrived, cur_time, timeout_time) -> bool`（u32 wrapping 比较，逐字复刻源表达式）；
  - `update_remote_health` 失败检查改为：`dead_connection = state.is_some_and(|st| !st.pending.is_empty() && ack_timeout(st.time_last_datagram_arrived, now_ms, DEFAULT_TIMEOUT_TIME as u32))`；
    `handshake_timed_out` 保留；`if dead_connection || handshake_timed_out` 共用原事件选择（CONNECTED → ID_CONNECTION_LOST 等）与 `close_connection_internal(i)`。
- 测试（`udp_peer.rs` 模块内 `remote_health_tests` 3 个新增）：
  - `ack_timeout_dead_connection_emits_connection_lost_and_frees_slot`：CONNECTED remote + pending + last=1000 → `update(12000)` → 事件 `ID_CONNECTION_LOST` guid=555，槽位释放、可靠性状态移除；
  - `ack_timeout_requires_pending_messages`：pending 空 → 无事件、槽位保持；
  - `recent_datagram_prevents_ack_timeout`：last=11000 → `update(12000)` → 无事件、槽位保持。
- 差异（登记）：
  - `timeoutTime` 不区分 `_DEBUG`（30000）与发布（10000）；
  - `time_last_datagram_arrived` 初值在 state 创建时以 `now_ms` 代替源 `Reset` 的 `GetTimeMS()`（同一时刻近似）；
  - 死连接只在 `update_remote_health`（等价 RunUpdateCycle 失败分支）检查，未在 `ReliabilityLayer::Update` 内部提前 `return` 跳过后续发送（源行为：dead 后本次 Update 直接返回）；
  - `close_connection_internal` 仍为简化版（不发通知/不维护 activeSystemList）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `AckTimeout` 公式按源（u32 回绕）实现；`timeLastDatagramArrived` 在收数据报时更新
- [x] pending 非空 + AckTimeout → `ID_CONNECTION_LOST` 事件 + 槽位释放/状态移除
- [x] pending 空或最近有数据报 → 不判定死连接
- [x] 既有 lib/集成测试全通过；fmt / clippy / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`AckTimeout`/`IsDeadConnection` 检测与 `ID_CONNECTION_LOST` |
| 测试 | `mc-net --lib` **164/164**（新增 remote_health_tests 3）；`udp_peer` 集成 **2/2**；`raknet_instance_udp` 1/1；`raknet_instance_packets` 1/1 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-052：上层 `ClientSideNetworkHandler` / `ServerSideNetworkHandler` 接线（登录/状态最小闭环）或 `RakNetInstance::send` 广播路径测试 |
