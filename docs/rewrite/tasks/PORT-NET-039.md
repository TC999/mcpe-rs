---
id: PORT-NET-039
title: "阶段 3 接线：最小真实 RakPeer（UdpRakPeer：离线握手 + ping/pong + ban，M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/udp_peer.rs
depends_on: [PORT-NET-011, PORT-NET-013, PORT-NET-014, PORT-NET-034, PORT-NET-035, PORT-NET-036, PORT-NET-037, PORT-NET-038]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 3 接线：用 `UdpTransport`（PORT-NET-038）+ 已 L0 golden 锁定的握手/连接模块实现最小真实 `RakPeer`
（`UdpRakPeer`），在本地回环完成：离线握手 `REQUEST_1 → REPLY_1 → REQUEST_2 → REPLY_2`（客户端进入
`REQUESTED_CONNECTION`、服务端分配 `UNVERIFIED_SENDER` 槽位）、封禁分支（`ID_CONNECTION_BANNED`）、
离线 ping/pong、`ID_OUT_OF_BAND_INTERNAL`/`ID_UNCONNECTED_PONG` 事件投递，以及封禁/连接尝试重试的驱动。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `startup(max_conn, port)` | - | `UdpTransport::bind`；`active=true`；`peer = PeerConnectionState::new(max_conn)` 且 `my_guid = guid` | L1 |
| `update(now)` | - | 泵收件箱（非阻塞）→ `handle_datagram`；驱动 `RequestedConnectionQueue::run_update_cycle`（发送 `REQUEST_1`；`failed_notify` → 投递 `ID_CONNECTION_ATTEMPT_FAILED` 事件） | L1 |
| 封禁 | sender IP 在 `BanList` | 回 `ID_CONNECTION_BANNED + OFFLINE_ID + my_guid`，丢弃 | L1 |
| 离线消息 | `is_offline_message(data)` | 按 id 分派：UNCONNECTED_PING(_OPEN_CONNECTIONS)→pong 回应 + 投递 `[request id]` 事件；UNCONNECTED_PONG→投递 `PongDelivery.data`；OUT_OF_BAND_INTERNAL→投递 `OutOfBandDelivery.data` | L1 |
| `REQUEST_1` | `handle_open_connection_request_1` | 回 `REPLY_1` | L1 |
| `REQUEST_2` | `resolve_request_2` | outcome/allow：`!allow`→`NO_FREE`；outcome≠0→`ALREADY_CONNECTED`；outcome==0 且允许 → `assign_system_address_to_remote_system_list`（`UNVERIFIED_SENDER`，mtu）→ recent 时回 `ID_IP_RECENTLY_CONNECTED`；否则回 `REPLY_2` | L1 |
| `REPLY_1`（客户端） | `parse_reply_1` → `build_request_2` | 发送 `REQUEST_2`（server_address = sender） | L1 |
| `REPLY_2`（客户端） | `parse_reply_2` | 移除对应请求尝试项；无 slot 时 `assign`（`REQUESTED_CONNECTION`，server guid/mtu）；发送 `ID_CONNECTION_REQUEST + client guid + now + doSecurity(0)`（空密码） | L1 |
| `CONNECTION_REQUEST`（服务端） | `parse_connection_request_packet`（空 incoming_password） | 更新该 remote `connect_mode`；回 `ACCEPTED` 或 `ID_INVALID_PASSWORD` | L1 |
| `CONNECTION_REQUEST_ACCEPTED`（客户端） | `handle_connection_request_accepted` | allow 时槽位 → `CONNECTED`、投递 producer 事件、发送 `NEW_INCOMING_CONNECTION` 与（非 already）`CONNECTED_PING`、更新 `PingTracker` | L1 |
| `NEW_INCOMING_CONNECTION`（服务端） | mode == `HANDLING_CONNECTION_REQUEST` | 槽位 → `CONNECTED`；投递原包事件 | L1 |
| `ping(host, port, only_reply_on_accepting)` | - | 发送 `ID_UNCONNECTED_PING(_OPEN_CONNECTIONS) + now(u64 BE) + OFFLINE_ID` | L1 |
| `send(...)` | - | 返回 false（可靠性层用户数据编码尚未接线） | L1 |
| `shutdown` | - | 丢弃 socket，`active=false`，清请求队列 | L1 |

## 3. 源行为笔记

- 组合来源：`ProcessOfflineNetworkPacket`（:4149-4960）：ban（:4157-4175）、`is_offline_message`（:4181-4225）、
  ping/pong（:4233-4296）、`ID_OUT_OF_BAND_INTERNAL`（:4297-4326）、`REQUEST_1/2`（:4711-4956）、
  `REPLY_1`（:4327-4455 的客户端流程 → `REQUEST_2`）、`REPLY_2`（:4455-... → `CONNECTION_REQUEST`）；
  `ProcessNetworkPacket` 的 `CONNECTION_REQUEST`/`NEW_INCOMING_CONNECTION`/`ACCEPTED` 分支（:5420-5699）；
  `AllowIncomingConnections`（:3723-3725 = `GetNumberOfRemoteInitiatedConnections() < GetMaximumIncomingConnections()`）；
  `RunUpdateCycle` 的 `requestedConnectionQueue` 循环（:5166-5315）。
- 各报文构造/解析/判定逻辑已由对应 PORT-NET-012/013/014/034/035/036/037 的 L0 golden 锁定；
  本卡仅组合并接入 `UdpTransport`。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`（新）：`UdpRakPeer`（实现 `raknet_instance::RakPeer`）：
  - 字段：`transport/active/guid/maximum_incoming_connections/offline_ping_response/error_state/peer: PeerConnectionState/
    requested: RequestedConnectionQueue/ban_list/pings/producer/local_ip_list/now_ms`；
  - 方法：`new(guid)`、`local_port()`、`update(now_ms)`（公开，驱动收包与请求队列）、`impl RakPeer`（`receive/send/my_guid/
    is_active/set_maximum_incoming_connections/startup/shutdown/connect/ping/set_offline_ping_response/error_state/set_error_state`）；
  - 内部：`send_raw`、`allow_incoming_connections`、`handle_datagram`、`handle_request_2`、`handle_reply_2`、
    `handle_connection_request`、`handle_connection_accepted`、`handle_new_incoming_connection`。
- 测试：`crates/mc-net/tests/udp_peer.rs` loopback 两实例：握手推进到客户端 `REQUESTED_CONNECTION`（server guid 1001、mtu 1492；
  服务端槽位 `UNVERIFIED_SENDER`、client guid 2002、mtu 1492；请求尝试项移除）；ping/pong 事件往返；`send` 返回 false。
- 差异（登记）：
  - `ID_CONNECTION_REQUEST` 及之后的 `ACCEPTED`/`NEW_INCOMING_CONNECTION` 在源中经可靠性层数据报（非离线消息）传输，
    本卡尚未接线可靠性层 datagram 编解码，因此 loopback 握手指验证到 `REPLY_2`；相关处理函数已实现待接；
  - `connect(host, port)` 仅支持 IPv4 字面量（不做 DNS）；
  - 客户端密码恒为空（源 `incomingPassword` 由用户设置）；
  - 多 socket/线程/安全层（`LIBCAT_SECURITY`）/`weInitiatedTheConnection`/`theirInternalSystemAddress`/`firstExternalID` 等未建模；
  - `send` 用户数据经可靠性层发送未接线（返回 false）；
  - `ping()` 的 `RakNet::GetTime` 以 `update` 传入的 `now_ms` 代替。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] loopback 两实例离线握手到 `REQUESTED_CONNECTION`（REQUEST_1→REPLY_1→REQUEST_2→REPLY_2）
- [x] 服务端 `REQUEST_2` 槽位分配（`UNVERIFIED_SENDER`、guid/mtu）
- [x] 离线 ping/pong 事件往返
- [x] `send` 暂返回 false、`connect` 非 IPv4 返回 false
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 接线：最小真实 `RakPeer`（UDP 离线握手/ping/ban） |
| 测试 | `cargo test -p mc-net --test udp_peer` **1/1**（loopback 握手到 `REQUESTED_CONNECTION` + ping/pong + send 未接入）；`mc-net --lib` **153/153** |
| golden | 无新增（组合既有 L0 golden 锁定模块）；既有 **34** 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-040：接线可靠性层数据报（`DatagramHeaderFormat`+`write_to_bit_stream`/`create_internal_packet_from_bit_stream`）使 `CONNECTION_REQUEST/ACCEPTED/NEW_INCOMING_CONNECTION` 与用户数据 `send/receive` 走通 |
