---
id: PORT-NET-046
title: "阶段 3 接线：RunUpdateCycle per-remote 周期段（心跳可靠 ping / 握手 10s 超时断连 / ping 调度，M5，L1 单元测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
  - crates/mc-net/src/raknet/connection_state.rs
  - crates/mc-net/tests/golden_assign_slot.rs
depends_on: [PORT-NET-035, PORT-NET-037, PORT-NET-044]
equivalence: L1
estimate: 1d
---

## 1. 目标

ADR-002 阶段 3：在 `UdpRakPeer::update(now)` 中实现源 `RunUpdateCycle` 的 per-remote 周期段（RakPeer.cpp:5343-5417 子集）：
心跳可靠 Ping、握手态 10 秒超时断连（投递失败/遗失通知并释放槽位）、以及周期 Ping 调度（`nextPingTime`/`occasionalPing`）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 心跳 | `CONNECTED` 且 `now > lastReliableSend && now - lastReliableSend > DEFAULT_TIMEOUT_TIME/2 (=5000)` 且该 remote `pending.is_empty()`（`messagesInResendBuffer==0`） | `ID_CONNECTED_PING + now(u64 BE)` 以 **RELIABLE** 发送；`lastReliableSend = now` | L1 |
| 心跳跳过 | pending 非空 | 不发送、不更新时间 | L1 |
| 握手超时 | `connectMode ∈ {RequestedConnection, HandlingConnectionRequest, UnverifiedSender}` 且 `now > connectionTime && now - connectionTime > 10000` | 按 mode 投递（源 :5375-5399 条件分支）：`RequestedConnection` → `ID_CONNECTION_ATTEMPT_FAILED`；`Connected` → `ID_CONNECTION_LOST`；`DisconnectAsap/DisconnectOnNoAck` → `ID_DISCONNECTION_NOTIFICATION`；guid=remote guid；随后关闭连接（槽位 `is_active=false/NoAction/清 address+guid`、移除可靠性状态） | L1 |
| Ping 调度 | `CONNECTED` 且 `now > nextPingTime` 且 `(occasionalPing \|\| lowestPing == 65535)` | `nextPingTime = now + 5000`；`ID_CONNECTED_PING + now` 以 **UNRELIABLE** 发送 | L1 |
| occasionalPing | 字段默认 false；`set_occasional_ping(true)` | 即使 lowestPing 非 65535 也按 5s 周期 ping | L1 |
| 槽位初始化 | `assign_system_address_to_remote_system_list` | `last_reliable_send = time`（源 :3420）、`next_ping_time = 0`（源 :3416） | L1（golden `assign_slot` 重新编译通过；输出字段不变，追加默认 0） |
| 既有行为 | 单/多连接握手、分片重组、NAK、心跳新增 ping 事件 | 既有集成 2/2 与 lib 测试保持通过 | L1 |

## 3. 源行为笔记

- `RunUpdateCycle` per-remote 循环（RakPeer.cpp:5318-5417）：
  - :5343-5355：`if (timeMS > remoteSystem->lastReliableSend && timeMS-remoteSystem->lastReliableSend > reliabilityLayer.GetTimeoutTime()/2 && connectMode==CONNECTED)` → `messagesInResendBuffer==0` → `PingInternal(systemAddress, true, RELIABLE)`；`lastReliableSend=timeMS`。
  - :5360-5407 失败条件：`IsDeadConnection()` / `(DISCONNECT_ASAP|DISCONNECT_ASAP_SILENTLY) && !IsOutgoingDataWaiting()` / `DISCONNECT_ON_NO_ACK && (AreAcksWaiting()==false || AckTimeout(timeMS))` / `(REQUESTED_CONNECTION|HANDLING_CONNECTION_REQUEST|UNVERIFIED_SENDER) && timeMS > connectionTime && timeMS-connectionTime > 10000` → 按 mode 生成 packet（`packet->data[0]`: REQUESTED_CONNECTION→`ID_CONNECTION_ATTEMPT_FAILED`、CONNECTED→`ID_CONNECTION_LOST`、else→`ID_DISCONNECTION_NOTIFICATION`；`packet->guid=remoteSystem->guid`；`packet->systemAddress=systemAddress`）→ `AddPacketToProducer` → `CloseConnectionInternal(systemAddress, false, true, 0, LOW_PRIORITY)`。
  - :5409-5417：`if (connectMode==CONNECTED && timeMS > nextPingTime && (occasionalPing || lowestPing == (unsigned short)-1))` → `nextPingTime = timeMS + 5000` → `PingInternal(systemAddress, true, UNRELIABLE)`。
- `defaultTimeoutTime = 10000`（RakPeer.cpp:241；`#ifdef _DEBUG` 为 30000，未区分）；`occasionalPing` 为 RakPeer 成员（`SetOccasionalPing`）。
- `AssignSystemAddressToRemoteSystemList` :3416-3420：`nextPingTime = 0; connectionTime = time; lastReliableSend = time;`。
- `PingInternal`（:3728-3741）：`ID_CONNECTED_PING + RakNet::GetTime()`，`performImmediate → SendImmediate(IMMEDIATE_PRIORITY, reliability, ...)`。

## 4. 映射设计

- `crates/mc-net/src/raknet/connection_state.rs`：`RemoteSystem` 增加 `last_reliable_send: u64`、`next_ping_time: u64`（Default 0）；`assign_system_address_to_remote_system_list` 设 `last_reliable_send = time; next_ping_time = 0`。
- `crates/mc-net/src/raknet/udp_peer.rs`：
  - 常量 `DEFAULT_TIMEOUT_TIME = 10000`、`HANDSHAKE_TIMEOUT_MS = 10000`；字段 `pub occasional_ping: bool`（默认 false）+ `set_occasional_ping(v)`；
  - `update(now)` 在 requested queue 之后、重发循环之前调 `update_remote_health(now)`；
  - `update_remote_health(now)`：遍历 `peer.remote_systems` active 槽位：心跳可靠 ping → 握手超时检查（失败则投递事件 + `close_connection_internal(i)` + continue）→ ping 调度；
  - `close_connection_internal(index)`：槽位失活/重置并移除该 remote 的 `RemoteReliability`（差异：未发 NOTIFICATION、未维护 activeSystemList）。
- 测试：`udp_peer.rs` 模块内 `remote_health_tests`：
  - `connected_remote_gets_reliable_heartbeat_ping_and_scheduled_ping`（CONNECTED remote，now=6002 → rx 收到 RELIABLE 与 UNRELIABLE 两种 `ID_CONNECTED_PING`；`last_reliable_send=6002`、`next_ping_time=11002`）；
  - `handshake_timeout_emits_attempt_failed_and_frees_slot`（REQUESTED_CONNECTION，now=11001 → `ID_CONNECTION_ATTEMPT_FAILED` 事件 guid=555，槽位释放）。
- 差异（登记）：
  - 失败检查只实现握手态 10s 超时分支（`IsDeadConnection` 需 per-remote 最近接收时间、`DISCONNECT_ASAP/ON_NO_ACK` 的 outgoing/ACK 等待状态未建模）；
  - `defaultTimeoutTime` 不区分 `_DEBUG`（30000）与发布（10000）；
  - `CloseConnectionInternal` 简化（不发 DISCONNECTION_NOTIFICATION、不维护 activeSystemList/引用等）；
  - 握手超时的 REQUESTED_CONNECTION 分支未发送最终 DISCONNECTION 通知（源也只发 ATTEMPT_FAILED packet）；
  - `ping` 报文构造与心跳/调度均在 `update()` 内同步 `send_internal`（源 SendImmediate 经可靠性层，等价）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 心跳：超过 `DEFAULT_TIMEOUT_TIME/2` 且无 pending → RELIABLE CONNECTED_PING，`last_reliable_send` 更新
- [x] 握手超时：REQUESTED_CONNECTION > 10000ms → 事件 `ID_CONNECTION_ATTEMPT_FAILED`（guid）并释放槽位
- [x] ping 调度：CONNECTED + `now > next_ping_time` + lowestPing==65535 → UNRELIABLE CONNECTED_PING，`next_ping_time = now+5000`
- [x] 既有 lib/udp_peer 测试全通过；fmt / clippy / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`RunUpdateCycle` per-remote 周期段（心跳/超时/ping 调度） |
| 测试 | `mc-net --lib` **158/158**（新增 remote_health_tests 2）；`udp_peer` 集成 **2/2** |
| golden | `golden_assign_slot` 1/1（`RemoteSystem` 新字段 `..Default::default()` 补齐，输出不变）；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-047：`Update` 多消息打包（`DatagramAssembly` + send_layer 堆消费）或 `RunUpdateCycle` 其余分支（DISCONNECT 状态/死连接检测）或 `RakNetInstance` 端到端接线 |
