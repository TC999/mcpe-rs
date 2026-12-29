---
id: PORT-NET-052
title: "阶段 3 接线：RakNetInstance::send 服务器广播路径经 UdpRakPeer 到达所有客户端（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/tests/raknet_instance_packets.rs
depends_on: [PORT-NET-048, PORT-NET-049, PORT-NET-050]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：补测 `RakNetInstance::send` 的 **server 广播分支**（`is_server → SendTarget::Unassigned + broadcast=true`）
经 `UdpRakPeer` 广播到所有已连接 client，并由各 client 的 `run_events` 分派到 `handle_ready`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 多客户端握手 | 1 server（host）+ client A(2002) + client B(3003) | 两个 client 的 `RakNetInstance::server_guid == 1001`；握手期间无 `handle_ready` | L1 |
| 服务器广播 | `server_inst.send(&Packet::Ready(ReadyPacket{type_: REQUESTEDCHUNKS}), &mut server_peer)`（`is_server=true`） | `RakNetInstance::send` 走 `peer.send(..., SendTarget::Unassigned, broadcast=true)`；`UdpRakPeer::send` 遍历所有 active+CONNECTED remote；A、B 均收到 `handle_ready(source=1001, type_=REQUESTEDCHUNKS)` | L1 |
| 既有单播测试 | `raknet_instance_packets` 中 ReadyPacket 双向单播 | 保持通过 | L1 |

## 3. 源行为笔记

- `RakNetInstance::send(Packet&)`（RakNetInstance.cpp:265-278）：`if (is_server) Send(bitStream, ..., UNASSIGNED_SYSTEM_ADDRESS, true)`；
  否则 `Send(..., serverGuid, false)`。
- `RakPeer::Send`（RakPeer.cpp:1618-... 广播遍历 `remoteSystemList` 中 connected）：本工程 `UdpRakPeer::send` 对
  `SendTarget::Unassigned + broadcast` 遍历 `remote_systems` 中 `is_active && connect_mode==CONNECTED` 的 remote（PORT-NET-041）。
- `ReadyPacket` write/read 与 `run_events` user-packet 分派（PORT-NET-007/008/050）。

## 4. 映射设计

- `crates/mc-net/tests/raknet_instance_packets.rs` 追加 `server_broadcast_send_reaches_all_clients`：
  host + 2 client 握手（`server_guid == 1001`）→ `server_inst.send(&Ready(REQUESTEDCHUNKS))` → 循环 `peer.update`/`inst.run_events` →
  断言 A、B 的 `handle_ready` 均记录 `(1001, ready::REQUESTEDCHUNKS)`。
- 差异（登记）：
  - 仅 `ReadyPacket`（status packet）；未测其它 packet / `is_logged_in` 门控；
  - 测试时间步进固定 10ms/tick。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 2 个 client 均收到服务器广播的 ReadyPacket（source=1001、type=REQUESTEDCHUNKS）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：RakNetInstance server 广播路径测试 |
| 测试 | `cargo test -p mc-net --test raknet_instance_packets` **2/2**（原单播 + 新广播）；`mc-net --lib` **164/164**；`raknet_instance_udp` 1/1；`udp_peer` 2/2 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-053：`ClientSideNetworkHandler`/`ServerSideNetworkHandler` 与 `NetEventCallback` 的最小接线（登录/状态流程） |
