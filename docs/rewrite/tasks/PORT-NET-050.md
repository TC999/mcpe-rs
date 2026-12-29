---
id: PORT-NET-050
title: "阶段 3 接线：RakNetInstance Packet 级端到端（ReadyPacket 经 UdpRakPeer 双向收发并回调 handle_ready，M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/tests/raknet_instance_packets.rs
depends_on: [PORT-NET-007, PORT-NET-008, PORT-NET-048, PORT-NET-049]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：验证 `RakNetInstance::send` / `send_to` 与 `run_events` 的 **Packet 级**路径：
用户包经 `UdpRakPeer` 数据报传输，接收端 `run_events` 走 `create_packet → read → handle` 分派到
`NetEventCallback::handle_ready`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 握手前置 | host/connect loopback | `client_inst.server_guid == 1001` 后开始 packet 流程；握手期间无 ready 回调 | L1 |
| client → server | `client_inst.send(&Packet::Ready(ReadyPacket{type_: CLIENTGENERATION}), &mut client_peer)` | 非 server → `SendTarget::Guid(server_guid)`；经 `UdpRakPeer` 数据报到达 server；server `run_events` 中 `ID_USER_PACKET_ENUM+READY=132` → `create_packet` → `ReadyPacket::read` → `handle` → `handle_ready(source=2002, type_=1)` | L1 |
| server → client | `server_inst.send_to(2002, &Packet::Ready(ReadyPacket{type_: REQUESTEDCHUNKS}), &mut server_peer)` | `SendTarget::Guid(2002)` 单播；client `run_events` → `handle_ready(source=1001, type_=2)` | L1 |
| 数据报路径 | `UdpRakPeer::send`（PORT-NET-048 异步） | 发送入 outgoing，下一次 `update` flush 打包发出；接收端 `dispatch_payload` 投递 producer → `run_events` | L1 |

## 3. 源行为笔记

- `RakNetInstance::send(Packet&)`（RakNetInstance.cpp:265-278）：server → `UNASSIGNED_SYSTEM_ADDRESS, true` 广播；
  否则 `Send(..., serverGuid, false)`；`send_to(guid, Packet&)`（:280-284）→ `Send(..., guid, false)`。
- `run_events`（:173-263）：`packet_id >= ID_USER_PACKET_ENUM` → `user_packet_id = packet_id - ID_USER_PACKET_ENUM`；
  `is_status_packet = user_packet_id <= READY`；`is_status_packet || is_server || is_logged_in` 才处理；
  `create_packet(packet_id)` → `packet.read(&mut bitstream)` → `packet.handle(event.guid, cb)`。
- `ReadyPacket`（ReadyPacket.h:6-36）：`write` 写 `ID_USER_PACKET_ENUM + packet_id::READY` + i8 type；`read` 读 i8。
  （PORT-NET-007/008 已移植并通过 golden）。
- `NetEventCallback::handle_ready(source, &ReadyPacket)`（net_event_callback.rs）。

## 4. 映射设计

- `crates/mc-net/tests/raknet_instance_packets.rs`（新）：
  - `PacketRecorder` 实现 `NetEventCallback::handle_ready` 记录 `(source, type_)`；
  - `ready_packet_roundtrip_between_instance_and_udp_peer`：server(1001)+client(2002) 握手 → client `send(Ready(CLIENTGENERATION))`
    → 断言 server 记录 `(2002, 1)` → server `send_to(2002, Ready(REQUESTEDCHUNKS))` → 断言 client 记录 `(1001, 2)`；
    每轮驱动 `peers.update(now)` 与 `insts.run_events(...)`。
- 差异（登记）：
  - 仅用 `ReadyPacket`（status packet，`<= READY`，不需要登录态）；未测 `is_logged_in` 门控与其它 packet 类型；
  - 未测 `RakNetInstance::send` 的 server 广播分支（`is_server → Unassigned+broadcast`）；
  - 依赖固定步进 loopback 投递（10ms/tick）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] client → server `ReadyPacket` 到达并被 `handle_ready` 回调（source/type 正确）
- [x] server → client `send_to` `ReadyPacket` 到达并被 `handle_ready` 回调（source/type 正确）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：RakNetInstance Packet 级端到端（ReadyPacket 双向） |
| 测试 | `cargo test -p mc-net --test raknet_instance_packets` **1/1**；`mc-net --lib` **161/161**；`raknet_instance_udp` **1/1**；`udp_peer` **2/2** |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-051：`RunUpdateCycle` 剩余分支（`IsDeadConnection` / DISCONNECT 状态机）或上层 `ClientSideNetworkHandler`/`ServerSideNetworkHandler` 接线 |
