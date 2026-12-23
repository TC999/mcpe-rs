---
id: PORT-NET-047
title: "阶段 3 接线：CONNECTED_PING 回应 CONNECTED_PONG 与 CONNECTED_PONG 更新 PingTracker（M5，L1 单元测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
depends_on: [PORT-NET-037, PORT-NET-046]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：在 `UdpRakPeer::dispatch_payload` 接入源 `ProcessNetworkPacket` 的 `ID_CONNECTED_PING` /
`ID_CONNECTED_PONG` 分支（RakPeer.cpp:5539-5573）：收到 CONNECTED_PING 回 CONNECTED_PONG；收到
CONNECTED_PONG 调用 `OnConnectedPong` 更新该 remote 的 `PingTracker`（`lowest_ping`/`write_index`/entries），
两者均不投递给用户（源 `rakFree_Ex`）。这样 PORT-NET-046 的周期 ping 调度在收到首个 PONG 后自然停止。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| CONNECTED_PING | `mode == CONNECTED` 且 `payload.len() == 9`（`ID_CONNECTED_PING + u64`） | 读 `sendPingTime`（u64 BE）→ 回 `ID_CONNECTED_PONG + sendPingTime + now(u64 BE)`（`send_internal(..., UNRELIABLE)`）；不推 producer | L1（`ID_CONNECTED_PONG` 构造在 PORT-NET-037 已 L0 golden） |
| CONNECTED_PONG | `mode == CONNECTED` 且 `payload.len() == 17` | 读 `sendPingTime`/`sendPongTime` → `PingTracker::on_connected_pong(send_ping_time, send_pong_time, now)`（ping=now-sendPingTime；clockDiff；lowest；writeIndex 回绕）；不推 producer | L1 |
| 长度不符 | 非 9 / 非 17 | 丢弃，不投递 | L1 |
| 非 CONNECTED 模式 | mode != Connected | 保留原行为（不处理 PING/PONG；差异见下） | L1 |
| 周期 ping 停止 | 收到 PONG 后 `lowest_ping != 65535` 且 `occasional_ping == false` | `update_remote_health` 的 ping 调度条件不再成立 | L1 |
| 既有测试 | 握手/单播/分片/NAK/多连接/心跳 | 全部保持通过 | L1 |

## 3. 源行为笔记

- `ProcessNetworkPacket` :5539-5555 `ID_CONNECTED_PONG`：`byteSize == sizeof(MessageID)+sizeof(RakNet::Time)*2`（17）→
  读 sendPingTime/sendPongTime → `OnConnectedPong(sendPingTime, sendPongTime, remoteSystem)` → `rakFree_Ex(data)`（不投递）。
- `ProcessNetworkPacket` :5556-5573 `ID_CONNECTED_PING`：`byteSize == sizeof(MessageID)+sizeof(RakNet::Time)`（9）→
  读 sendPingTime → 写 `ID_CONNECTED_PONG + sendPingTime + RakNet::GetTime()` →
  `SendImmediate(IMMEDIATE_PRIORITY, UNRELIABLE, 0, systemAddress, ...)` → `rakFree_Ex(data)`。
- `OnConnectedPong`（:4008-4032，PORT-NET-037 L0 golden）：见 `connection_accepted::PingTracker::on_connected_pong`。
- `RunUpdateCycle` ping 调度（:5410）：`occasionalPing || lowestPing == (unsigned short)-1` → PONG 更新 lowestPing 后不再每 5s ping。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs` 的 `dispatch_payload`：在 `ID_NEW_INCOMING_CONNECTION` 分支之后、
  `_ if mode == ConnectMode::Connected` 之前新增两个 match 分支：
  - `message_id::ID_CONNECTED_PING`：`mode == ConnectMode::Connected && payload.len() == 9` → 解析 `sendPingTime` →
    构造 `ID_CONNECTED_PONG + sendPingTime + now` → `send_internal(..., 0, UNRELIABLE, 0, sender, now_ms)`；
  - `message_id::ID_CONNECTED_PONG`：`mode == ConnectMode::Connected && payload.len() == 17` → 解析两时间 →
    `remote_state_mut(sender).pings.on_connected_pong(...)`。
- 测试（`udp_peer.rs` 模块内 `remote_health_tests`）：
  - `connected_ping_gets_pong_reply`：rx 发送 datagram 内 `[ID_CONNECTED_PING]+1000(u64 BE)`；`peer.update(5000)` → 收到
    `ID_CONNECTED_PONG + 1000 + 5000`（长度 17）；`peer.receive() == None`；
  - `connected_pong_updates_ping_tracker`：rx 发送 `[ID_CONNECTED_PONG]+1000+2000`；`peer.update(3000)` →
    `lowest_ping == 2000`、`entries[0].ping_time == 2000`、`clock_differential == 0`、`write_index == 1`、无 producer 事件。
- 差异（登记）：
  - 仅 `ConnectMode::Connected` 处理 PING/PONG（源在非 UNVERIFIED_SENDER 的其它模式中也会处理；UNVERIFIED_SENDER 收到非
    CONNECTION_REQUEST 的源会 CloseConnection + ban，本卡未建模）；
  - 长度不符的 PING/PONG 在此被丢弃（源默认分支对 `< ID_TIMESTAMP` 的 data 也丢弃，等价）；
  - `GetTime()` 使用 `update` 传入的 `now_ms`，与 PORT-NET-041+ 一致；
  - 回应 PONG 走 `send_internal`（UNRELIABLE 数据报），与源 `SendImmediate(IMMEDIATE_PRIORITY, UNRELIABLE)` 等价。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 收到 CONNECTED_PING（9 字节）→ 回 CONNECTED_PONG + sendPingTime + now；不投递
- [x] 收到 CONNECTED_PONG（17 字节）→ PingTracker 更新（lowest_ping=now-sendPingTime、clockDiff、write_index）；不投递
- [x] 长度不符丢弃；非 Connected 不处理（差异登记）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：CONNECTED_PING/CONNECTED_PONG 分派 |
| 测试 | `mc-net --lib` **160/160**（新增 remote_health_tests 2）；`udp_peer` 集成 **2/2** |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-048：`Update` 多消息打包（`DatagramAssembly` + send_layer 堆消费）或 `RakNetInstance` 端到端接线（host/connect/announce/run_events + UdpRakPeer loopback） |
