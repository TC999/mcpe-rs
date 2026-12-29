---
id: PORT-NET-053
title: "阶段 3 接线：ClientSideNetworkHandler 的 NetEventCallback 适配器（ClientNetworkCallback）+ LoginPacket 端到端（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-008, PORT-NET-009, PORT-NET-049, PORT-NET-050]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：把 `ClientSideNetworkHandler`（PORT-NET-009）接到 `NetEventCallback` 回调面，
使其能被 `RakNetInstance::run_events(Some(&mut cb), peer, now)` 驱动：

`on_connect(host_guid)` → `ClientSideNetworkHandler::on_connect(host_guid, user_name, sink)`
（源 `ClientSideNetworkHandler::onConnect` :82-90：记录 serverGuid、clearChunksLoaded、发送 `LoginPacket`）；
`on_unable_to_connect()`/`on_disconnect(guid)` → 标志位（源仅日志/依赖未移植的客户端状态）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 适配器构造 | `ClientNetworkCallback::new(&mut handler, &mut sink, "Steve")` | 保存 handler/sink/user_name，`unable_to_connect=false`/`disconnected=false` | L1 |
| `on_connect(guid)` | `NetEventCallback::on_connect` | 调 `handler.on_connect(guid, user_name, sink)`：`handler.server_guid=guid`；sink 收到 `LoginPacket{client_name=user_name, client_network_version=NETWORK_PROTOCOL_VERSION, client_network_lowest_supported_version=NETWORK_PROTOCOL_VERSION}`（源 :82-90） | L1（`on_connect` 的 LoginPacket 构造已有 PORT-NET-009 L0 golden） |
| `on_unable_to_connect()` | - | `unable_to_connect=true`（源 :92-95 仅 LOG） | L1 |
| `on_disconnect(guid)` | - | `disconnected=true`（源 :97-114 的 level/gui 清理未移植，差异登记） | L1 |
| 端到端 | server `host`(guid 1001) + client `connect`(guid 2002) + `run_events(Some(&mut ClientNetworkCallback), client_peer, now)` | client 握手完成 → `on_connect(1001)` → sink 缓冲 `LoginPacket` → `client_inst.send(&packet, ...)` → server `run_events` → `handle_login(source=2002, LoginPacket{name="Steve", 版本字段})`；`handler.server_guid==1001` | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::onConnect(const RakNetGUID& hostGuid)`（ClientSideNetworkHandler.cpp:82-90）：
  `serverGuid = hostGuid; clearChunksLoaded(); LoginPacket packet(minecraft->user->name.c_str(), SharedConstants::NetworkProtocolVersion); raknetInstance->send(packet);`。
- `onUnableToConnect()`（:92-95）：仅 `LOGI`。
- `onDisconnect(const RakNetGUID& guid)`（:97-114）：若 `level` 存在 → `isClientSide=false`、移除其它玩家实体；`#ifndef STANDALONE_SERVER` → `minecraft->gui.addMessage("Disconnected from server")`。
- `NetEventCallback::onConnect/onUnableToConnect/onDisconnect`（net_event_callback.rs 已实现为 trait 默认空方法，PORT-NET-008）。

## 4. 映射设计

- `crates/mc-net/src/client_handler.rs`：
  - 新增 `pub struct ClientNetworkCallback<'a> { handler: &'a mut ClientSideNetworkHandler, sink: &'a mut dyn PacketSink, user_name: String, unable_to_connect: bool, disconnected: bool }`；
  - `new(handler, sink, user_name: impl Into<String>)`；
  - `impl NetEventCallback for ClientNetworkCallback<'_>`：`on_connect` → `handler.on_connect(host_guid, &user_name, &mut *sink)`；`on_unable_to_connect`→flag；`on_disconnect`→flag；
  - 新增 `use crate::net_event_callback::NetEventCallback;`。
- 测试：
  - `client_handler.rs` 单测 `client_network_callback_wires_on_connect_and_flags`：on_connect(1001) → sink 收到 LoginPacket、server_guid=1001；unable/disconnected 标志；
  - `tests/raknet_instance_handlers.rs`：server host(1001)+client connect(2002)，每轮 `run_events(Some(&mut ClientNetworkCallback))`，sink 捕获的 LoginPacket 经 `client_inst.send` 发出 → server `Recorder::handle_login` 记录 `(2002, LoginPacket{Steve, NETWORK_PROTOCOL_VERSION, NETWORK_PROTOCOL_VERSION})`。
- 差异（登记）：
  - Rust 以适配器（`ClientNetworkCallback`）而非让 `ClientSideNetworkHandler` 直接实现 trait（因 sink/user_name 注入）；
  - `on_disconnect` 仅置标志，未做 level 实体移除与 GUI 消息（依赖未移植的客户端对象）；
  - `ClientSideNetworkHandler` 的其余 `handle_*`（LoginStatus/Ready/ChunkData 等经 `NetEventCallback` 回调面）尚未接入适配器（当前由显式方法调用，PORT-NET-009 已按此设计）；
  - `onUnderstand` 等日志输出不建模。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `ClientNetworkCallback` 实现 `NetEventCallback`：on_connect 经 handler 发 LoginPacket、记录 server_guid
- [x] `on_unable_to_connect`/`on_disconnect` 置标志
- [x] 端到端：client 握手后 LoginPacket 经 `UdpRakPeer` 到达 server，`handle_login` 回调收到正确用户名与版本字段
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ClientSideNetworkHandler` → `NetEventCallback` 适配器 + 登录端到端 |
| 测试 | `mc-net --lib` **165/165**（新增 1）；`raknet_instance_handlers` **1/1**；`raknet_instance_udp` 1/1；`raknet_instance_packets` 2/2；`udp_peer` 2/2 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-054：ServerSideNetworkHandler 的 `handle_login`/`handle_ready` 等（LoginStatus/Ready 回应）或 client `handle_login_status` 的 `is_logged_in` 闭环 |
