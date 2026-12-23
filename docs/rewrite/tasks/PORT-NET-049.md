---
id: PORT-NET-049
title: "阶段 3 接线：RakNetInstance 与 UdpRakPeer 端到端集成（host/connect/announce_server/run_events，M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/tests/raknet_instance_udp.rs
depends_on: [PORT-NET-008, PORT-NET-011, PORT-NET-039, PORT-NET-048]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：把阶段 1 协议无关层 `RakNetInstance` 与阶段 3 真实 `UdpRakPeer`（实现 `RakPeer` trait）
端到端接起来，在本地回环上验证 `host` / `connect` / `announce_server` / `run_events` 的完整流程。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| host | `server_inst.host("Test Server", 0, 4, &mut server_peer)` | `set_maximum_incoming_connections(4)` + `startup(4, 0)` → 绑定随机端口（`local_port() != 0`）；`is_server=true` | L1 |
| announce_server | `server_inst.announce_server("Test Server", &mut server_peer)` | `BitStream::write_rak_string("APP_IDENTIFIER+Test Server")` 作为 offline ping response | L1 |
| connect | `client_inst.connect("127.0.0.1", port, &mut client_peer)` | `Shutdown(500)`（未激活跳过）+ `startup(4, 0)` + `Connect(host, port)` → 握手开始 | L1 |
| run_events 回调 | loopback 握手进度 | client 收到 `ID_CONNECTION_REQUEST_ACCEPTED` → `on_connect(1001)`、`server_guid=1001`；server 收到 `ID_NEW_INCOMING_CONNECTION` → `on_new_client(2002)` | L1 |
| UNCONNECTED_PONG | `client_peer.ping("127.0.0.1", port, true)`（OPEN_CONNECTIONS） | server 回 pong（含 offline ping response）；client `run_events` → `handle_unconnected_pong(... APP_IDENTIFIER, false)` → `available_servers` 新增项 name="Test Server"、address.port=port | L1 |
| unable_to_connect | 无（成功路径） | `recorder.unable == 0` | L1 |

## 3. 源行为笔记

- `RakNetInstance::host`（RakNetInstance.cpp:35-52）/`connect`（:73-99）/`announce_server`（:54-71）/`run_events`（:173-263）
  已在 PORT-NET-011 移植并通过 FakePeer 单测；本卡以真实 `UdpRakPeer` 走同一调用面。
- `run_events` 对事件的解释：`ID_NEW_INCOMING_CONNECTION` → `on_new_client(event.guid)`；
  `ID_CONNECTION_REQUEST_ACCEPTED` → `server_guid = event.guid` + `on_connect`；
  `ID_UNCONNECTED_PONG` → 读 u32 pingMS + `read_rak_string` → `handle_unconnected_pong`（前缀 APP_IDENTIFIER / 退回 MINECON）。
- `UdpRakPeer` 阶段 3 行为（PORT-NET-039..048）：离线握手、可靠性层、packed 数据报、`ID_UNCONNECTED_PONG` 交付
  （`offline::unconnected_pong_delivery` 保留 payload tail）与 `ID_CONNECTED_PING/PONG`。

## 4. 映射设计

- `crates/mc-net/tests/raknet_instance_udp.rs`（新）：
  - `Recorder` 实现 `NetEventCallback`（`on_connect`/`on_new_client`/`on_unable_to_connect`/`on_disconnect`）；
  - `host_connect_announce_and_run_events_over_loopback`：server(guid 1001) host+announce；client(guid 2002) connect；
    loop 驱动 `peer.update(now)` + `inst.run_events(Some(&mut rec), peer, now)`，直到 `on_connect(1001)` 与 `on_new_client(2002)`；
    断言 `server_guid == 1001`、`unable == 0`；随后 `client_peer.ping("127.0.0.1", port, true)`，再循环直到 server list 非空，
    断言 `name == "Test Server"`、`address.port == port`。
- 差异（登记）：
  - 未测 `RakNetInstance::send`/`send_to` 的 Packet 级收发（需要具体 packet 实现与上层 handler；另卡）；
  - 未测 `ping_for_hosts` 的 255.255.255.255 广播（loopback 不适用；用单播 `ping` 验证同一 `UNCONNECTED_PONG` 处理路径）；
  - 未测断连回调（`on_disconnect`）；
  - 测试时间驱动为固定步进（10ms/tick），依赖 loopback 实时投递。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] host/connect loopback 完成握手并触发 `on_connect(1001)` / `on_new_client(2002)`
- [x] `server_guid == 1001`、`unable == 0`
- [x] `announce_server` + `ping` → `run_events` 把服务器加入 `available_servers`（name/address 正确）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`RakNetInstance` + `UdpRakPeer` 端到端集成 |
| 测试 | `cargo test -p mc-net --test raknet_instance_udp` **1/1**；`mc-net --lib` **161/161**；`udp_peer` 集成 **2/2** |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-050：`RakNetInstance::send/send_to` Packet 级端到端（client/server handler 最小闭环）或 `RunUpdateCycle` 剩余分支（IsDeadConnection/DISCONNECT 状态机） |
