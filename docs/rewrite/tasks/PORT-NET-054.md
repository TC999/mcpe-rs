---
id: PORT-NET-054
title: "阶段 3 接线：ServerSideNetworkHandler 登录入口（版本校验 + LoginStatus 单播回应）+ 客户端 LoginStatus 闭环（is_logged_in）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/src/raknet_instance.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-007, PORT-NET-008, PORT-NET-010, PORT-NET-053]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：打通登录握手两端：

- 服务端 `ServerSideNetworkHandler::handle(LoginPacket*)` 的前置校验与 `LoginStatusPacket` 单播回应
  （源 ServerSideNetworkHandler.cpp:171-192：level 存在、`_allowIncoming`、新旧版本判断、发 LoginStatus）；
- 服务端 `NetEventCallback` 适配器 `ServerNetworkCallback`（handle_login 经 handler 处理）；
- 客户端 `ClientSideNetworkHandler::handle(LoginStatusPacket*)`（源 ClientSideNetworkHandler.cpp:116-134）：
  Success → `raknetInstance->setIsLoggedIn(true)`，ClientOld/ServerOld → 断开屏幕文本；
- 端到端：client 握手 + LoginPacket → server 校验回发 LoginStatus(Success) → client `is_logged_in=true`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| server login 前置检查 | `level=None` 或 `allow_incoming=false` | 不发任何包（源 :173-174 直接 return） | L1 |
| server 版本判定 | `client_network_version < 9` | 回 `LoginStatus{status=FAILED_CLIENT_OLD(1)}`（源 :182,185） | L1 |
| server 版本判定 | `client_version>=9` 且 `client_lowest_supported > 9` | 回 `LoginStatus{status=FAILED_SERVER_OLD(2)}`（源 :183,185） | L1 |
| server 版本判定 | 两个条件同时成立且 client_version<9 | client_old 优先 → FAILED_CLIENT_OLD（源 :185 三元） | L1 |
| server 版本判定 | `client_version==9` 且 `client_lowest_supported==9` | 回 `LoginStatus{status=SUCCESS(0)}`，`sink.send_to(source, ...)` | L1 |
| client LoginStatus Success | `handle_login_status(LoginStatus{0})` | 不设断开屏幕；`run_events` 派发后 `RakNetInstance.is_logged_in=true`（源 :117-120） | L1 |
| client LoginStatus ClientOld | `status=1` | 屏幕文本 `Could not connect: Outdated client!`；is_logged_in 不变（源 :122-127） | L1 |
| client LoginStatus ServerOld | `status=2` | 屏幕文本 `Could not connect: Outdated server!`；is_logged_in 不变（源 :128-133） | L1 |
| 门控 | 未登录时收到非状态包（如 SetTime）；登录成功后收到 | 前者不派发；后者 `handle_set_time` 被调用（源 :226 门控） | L1 |
| 端到端 | host(1001)+client connect(2002)，`ServerNetworkCallback` 回应 | client `handler.server_guid==1001`、`client_inst.is_logged_in==true`、`handler.disconnection_message==None` | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(LoginPacket*)`（ServerSideNetworkHandler.cpp:171-231）：
  1. `if (!level) return; if (!_allowIncoming) return;`
  2. `oldClient = clientNetworkVersion < NetworkProtocolLowestSupportedVersion;`
     `oldServer = clientNetworkLowestSupportedVersion > NetworkProtocolVersion;`
  3. `loginStatus = oldClient ? Failed_ClientOld : Failed_ServerOld`（仅有任一为真时）
  4. `LoginStatusPacket(loginStatus).write(bs); rakPeer->Send(bs, HIGH_PRIORITY, RELIABLE_ORDERED, 0, source, false);`
  5. `if (Success != loginStatus) return;` 之后 `new ServerPlayer / initAbilities / owner / name /
     _pendingPlayers.push_back / getCubes 抬升 / moveTo / StartGamePacket(source)`。
- `ClientSideNetworkHandler::handle(LoginStatusPacket*)`（ClientSideNetworkHandler.cpp:116-134）：
  Success → `raknetInstance->setIsLoggedIn(true); return;`；ClientOld/ServerOld → LOGI +
  `minecraft->setScreen(new DisconnectionScreen(...))`（仅非 STANDALONE_SERVER）。
- `RakNetInstance::runEvents` 的用户包门控（RakNetInstance.cpp:223-233）：
  `isStatusPacket = userPacketId <= PACKET_READY`；`isStatusPacket || _isServer || _isLoggedIn` 才派发。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - `ServerPacketSink` 增加 `fn send_to(&mut self, guid: u64, packet: Packet)`（源 `rakPeer->Send(..., source, false)` 单播）；
  - `ServerSideNetworkHandler::handle_login(&mut self, level: Option<&Level>, source: u64, packet: &LoginPacket, sink: &mut dyn ServerPacketSink) -> Option<i32>`：
    按源顺序做前置检查 → 版本判定 → `send_to(source, LoginStatus)` → 返回 `Some(login_status)`；前置检查失败返回 `None`；
    `Success` 之后的 ServerPlayer/pending/StartGame 分支不在本卡（依赖 ServerPlayer 与 Level 碰撞接口，差异登记，留后续卡）；
  - `ServerNetworkCallback<'a> { handler, sink, level: Option<&'a Level> }` 实现 `NetEventCallback::handle_login` → `handler.handle_login(...)`；
  - 更新内部 `RecordSink` 实现 `send_to`。
- `crates/mc-net/src/client_handler.rs`：
  - `ClientSideNetworkHandler` 增字段 `disconnection_message: Option<String>`（源 setScreen 等价）；
  - `handle_login_status(&mut self, packet: &LoginStatusPacket) -> bool`：Success → true；ClientOld → 屏幕文本；ServerOld → 屏幕文本；其它 → false；
  - `ClientNetworkCallback` 实现 `NetEventCallback::handle_login_status` → 调 `handler.handle_login_status(packet)`。
- `crates/mc-net/src/raknet_instance.rs`：
  - `run_events` 派发 `Packet::LoginStatus` 时：若 `!is_server && status==SUCCESS` → 调 `set_is_logged_in(true)`
    （等价于源 handler 内 `raknetInstance->setIsLoggedIn(true)`；Rust 借用限制下由 run_events 在回调后设置，差异登记）；
  - 仅在 `callback` 存在时处理（源 `if (callback)` 包裹）。
- 差异（登记）：
  - 服务端 Success 后的 ServerPlayer/pending/StartGame 未做；
  - 客户端断开屏幕以字符串字段记录，未实现 UI；
  - `setIsLoggedIn(true)` 由 `run_events` 在 LoginStatus 派发后执行（非 handler 内）；
  - `ServerPacketSink::send_to` 是新增 trait 方法（源为 rakPeer->Send 单播）。
- unsafe：无。新依赖：无。

## 5. 验收标准

 - [x] `ServerSideNetworkHandler::handle_login` 覆盖前置检查 / 三类版本判定 / Success 单播回应
 - [x] `ServerNetworkCallback` 经 `NetEventCallback::handle_login` 转发；`ClientNetworkCallback` 转发 `handle_login_status`
 - [x] 客户端 LoginStatus 三态处理与 `disconnection_message`
 - [x] 端到端：client 登录后 `is_logged_in=true`；门控前后非状态包被丢弃/放行
 - [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端登录入口 + 客户端 LoginStatus 闭环 |
| 测试 | `mc-net --lib` **169/169**（新增 4：server `handle_login_requires_level_and_allow_incoming` + `handle_login_version_decision_matrix`、client `handle_login_status_success_and_failure_screens` + `client_network_callback_forwards_login_status`）；`raknet_instance_handlers` **2/2**（新增 `login_status_closes_loop_and_gates_user_packets`）；`cargo test -p mc-net` 全绿 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | `LoginStatus` 属于状态包（userPacketId<=3）始终放行；非状态包在客户端未登录时被门控丢弃，登录后放行——端到端测试分阶段（握手→门控探针→LoginStatus→放行探针）验证 |
| 后续 | PORT-NET-055：ServerSideNetworkHandler handle_ready（onReady_ClientGeneration）或 Login Success 后 ServerPlayer/pending/StartGame 分支 |
