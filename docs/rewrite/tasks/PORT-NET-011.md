---
id: PORT-NET-011
title: "RakNetInstance 协议无关层（runEvents / 服务器列表 / 发包）+ ADR-002（M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet_instance.rs
  - crates/mc-net/src/lib.rs
  - docs/rewrite/adr/ADR-002-raknet-transport.md
depends_on: [PORT-NET-010]
equivalence: L1
estimate: 2d
---

## 1. 目标

依 ADR-002（自研 RakNet 子集、分阶段）落地阶段 1：把 `RakNetInstance`（源
`network/RakNetInstance.{h,cpp}`）中与 RakNet 协议栈内部无关的逻辑移植到 `mc-net`，
并以 `RakPeer` trait 作为后续真实 RakNet 子集实现的接缝。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 构造默认 | - | `new` | `server_guid=0`、`is_server=false`、`is_logged_in=false`、列表空 | L1 |
| 原生事件分发 | `callback` 非空 | `ID_NEW_INCOMING_CONNECTION` | `on_new_client(guid)` | L1 |
| 原生事件分发 | 同上 | `ID_CONNECTION_REQUEST_ACCEPTED` | `server_guid = guid` 且 `on_connect(guid)` | L1 |
| 原生事件分发 | 同上 | `ID_CONNECTION_ATTEMPT_FAILED` | `on_unable_to_connect()` | L1 |
| 原生事件分发 | 同上 | `ID_DISCONNECTION_NOTIFICATION` / `ID_CONNECTION_LOST` | `on_disconnect(guid)` | L1 |
| 原生事件分发 | 同上 | `ID_UNCONNECTED_PONG` | 读 `TimeMS(u32)` + `RakString`；`APP_IDENTIFIER` 不匹配再试 `APP_IDENTIFIER_MINECON`（命中则 `is_special=true` 且插头部） | L1 |
| 用户包门控 | 未登录非服务器 | user id > `PACKET_READY`(3) | 不 `createPacket`/`read`/`handle` | L1 |
| 用户包门控 | 未登录非服务器 | state/status 包（user id ≤ 3） | 分发（`ReadyPacket` 等） | L1 |
| 用户包门控 | `is_logged_in=true` 或 `is_server=true` | 任意注册包 | `createPacket → read(payload) → handle(guid, callback)` | L1 |
| 无 callback | `callback=None` | 任意事件 | 仅消费事件，不更新 `server_guid`、不分发、不处理 pong | L1 |
| 服务器列表维护 | `is_pinging_for_servers` | `now - last_ping > 1000` | 删除 `now - ping_time > 3000` 的服务器，重新 `ping_for_hosts(ping_port)` | L1 |
| `handle_unconnected_pong` | - | 数据/地址/appid/insertAtBeginning | 前缀不等或过短 → -1；同地址 → 更新 ping_time/name（等长 → name=""）；新地址 → push 或 insert(0) | L1 |
| `ping_for_hosts` | 未 active | basePort | 先 `startup(4, 0)`；记录 ping_port/last_ping_time；对 4 个端口向 `255.255.255.255` 发 ping（onlyReply=true） | L1 |
| `send(Packet&)` | `is_server=true` | - | `Send(data, HIGH, RELIABLE, 0, UNASSIGNED, broadcast=true)` | L1 |
| `send(Packet&)` | `is_server=false` | - | `Send(data, HIGH, RELIABLE, 0, serverGuid, broadcast=false)` | L1 |
| `send(guid, Packet&)` | - | guid | `Send(data, HIGH, RELIABLE, 0, guid, false)` | L1 |
| `host` | - | port/maxConnections | active 先 `shutdown(500)`；`set_maximum_incoming_connections`；`startup(max, port)`；`is_server=true`、`is_pinging=false`；返回 startup 结果 | L1 |
| `connect` | - | host/port | `is_logged_in=false`；active 先 `shutdown(500)`；`startup(4,0)` 成功才 `connect(host,port)`；`is_server=false`、`is_pinging=false` | L1 |
| `disconnect` | active | - | `shutdown(500)`；清 `is_logged_in/is_server/is_pinging` | L1 |
| `announce_server` | `is_server && active` | name | `SetOfflinePingResponse(BitStream(RakString(APP_IDENTIFIER+name)))`；否则不动 | L1 |
| `stop_ping_for_hosts` | 正在 ping | - | `shutdown(0)`；`is_pinging=false` | L1 |
| `is_my_local_guid` | - | guid | `is_active && my_guid == guid` | L1 |
| `is_probably_broken` / `reset_is_broken` | - | - | `errorState < -100`；reset 置 0 | L1 |

## 3. 源行为笔记

- `RakNetInstance.cpp:12-13`：`APP_IDENTIFIER = "MCCPP;" "Demo" ";"`（`APP_VERSION_STRING` 在
  AppConstants.h）、`APP_IDENTIFIER_MINECON = "MCCPP;MINECON;"`。
- `:35-52` `host`：`if (IsActive()) Shutdown(500); SetMaximumIncomingConnections(max);
  Startup(max, &SocketDescriptor(port,0), 1); _isServer=true; isPingingForServers=false; return
  result == RAKNET_STARTED;`
- `:54-71` `announceServer`：仅在 `_isServer && IsActive()` 时构造
  `connectionData = APP_IDENTIFIER + localName`，`BitStream::Write(RakString)`（长度 u16 小端 + 原始字节，
  即 `BitStream.cpp:1181-1193` → `RakString::Serialize`）后 `SetOfflinePingResponse(data, bytes)`。
- `:73-99` `connect`：`_isLoggedIn=false`；active 先 `Shutdown(500)`；`Startup(4, socket(0,0))`；
  `_isServer=false; isPingingForServers=false`；成功后 `Connect(host, port, NULL, 0, NULL, 0, 12, 500, 0)`。
- `:101-110` `disconnect`：active → `Shutdown(500)`；清三个标志。
- `:112-126` `pingForHosts`：未 active 先 `Startup(4, socket(0,0))`；`isPingingForServers=true`；
  `pingPort=basePort; lastPingTime=GetTimeMS();` 对 `i in 0..4` 调 `Ping("255.255.255.255", basePort+i, true)`。
- `:161-171` `isProbablyBroken: errorState < -100`、`resetIsBroken: errorState=0`、
  `isMyLocalGuid: IsActive() && GetMyGUID()==guid`。
- `:173-263` `runEvents`：`while ((ev = Receive()) != NULL)`：
  - `packetId = data[0]; BitStream activeBitStream(data+1, length-1, false);`
  - `if (callback)` 内分派：`< ID_USER_PACKET_ENUM` 的 `ID_*`（`NEW_INCOMING_CONNECTION→onNewClient`、
    `CONNECTION_REQUEST_ACCEPTED→serverGuid=guid; onConnect`、`CONNECTION_ATTEMPT_FAILED→onUnableToConnect`、
    `DISCONNECTION_NOTIFICATION/CONNECTION_LOST→onDisconnect`、`UNCONNECTED_PONG→Read(TimeMS) +
    Read(RakString) + handleUnconnectedPong`）；
  - 否则 `userPacketId = packetId - 129; isStatusPacket = userPacketId <= PACKET_READY;`
    `if (isStatusPacket || _isServer || _isLoggedIn) createPacket → read → handle`；
  - `DeallocatePacket(ev)`；
  - 循环后 `if (isPingingForServers && now - lastPingTime > 1000)`：删 `now - pingTime > 3000` 的项，
    再 `pingForHosts(pingPort)`。
- `:265-284` `send`：`BitStream bs; packet.write(&bs);` 服务器 →
  `Send(&bs, priority, reliability, 0, UNASSIGNED_SYSTEM_ADDRESS, true)`；客户端 →
  `Send(&bs, priority, reliability, 0, serverGuid, false)`。带 guid 的重载 → `broadcast=false`。
- `Packet::Packet()`（Packet.cpp:7-9）：`priority=HIGH_PRIORITY(1)`、`reliability=RELIABLE(2)`；
  源包头无覆写。
- `:699-736` `handleUnconnectedPong`：前缀检查（`GetLength() >= appLen` 且前 appLen 字节相等，
  否则 -1）；已存在同 `SystemAddress` → 更新 `pingTime` 与 `name`（`data.GetLength()==appLen` 时 name=""）
  返回下标；否则新建（`insertAtBeginning` → `insert(begin)` 返回 0，否则 `push_back` 返回末下标）。
- `MessageIdentifiers.h`：`ID_USER_PACKET_ENUM = 129`；`ID_CONNECTION_REQUEST_ACCEPTED=16`、
  `ID_CONNECTION_ATTEMPT_FAILED=17`、`ID_NEW_INCOMING_CONNECTION=19`、
  `ID_DISCONNECTION_NOTIFICATION=21`、`ID_CONNECTION_LOST=22`、`ID_UNCONNECTED_PONG=28`
  （顺序枚举由脚本按序还原核对）。
- `RakNetTime.h:13` `typedef uint32_t TimeMS` → pong 的 time 读 4 字节。

## 4. 映射设计

- `docs/rewrite/adr/ADR-002-raknet-transport.md`：决定自研 RakNet 子集（分阶段），不引入
  `rust-raknet`（避免 tokio 与协议版本不兼容；可逐字节对拍源 C++）。
- `crates/mc-net/src/raknet_instance.rs`（新模块）：
  - 常量：`APP_IDENTIFIER` / `APP_IDENTIFIER_MINECON`、`message_id::*`、
    `PacketPriority` / `PacketReliability`（枚举）、`DEFAULT_PACKET_PRIORITY/RELIABILITY`；
  - `SystemAddress`、`PeerEvent`、`SendTarget`、`trait RakPeer`（`RakPeerInterface` 使用面子集）；
  - `PingedCompatibleServer`、`RakNetInstance`（`new/set_is_logged_in/host/announce_server/connect/
    disconnect/ping_for_hosts/stop_ping_for_hosts/get_server_list/clear_server_list/is_probably_broken/
    reset_is_broken/is_my_local_guid/run_events/send/send_to/handle_unconnected_pong`）。
- 差异：
  - 源 `MINECON` 宏分支未建模（`announceServer` 固定 `APP_IDENTIFIER`；`handleUnconnectedPong` 的
    MINECON 重试已实现）；
  - 源 `data[0]`/`length-1` 在空事件/长度 0 时是 UB；Rust 空事件跳过；
  - 源 `runEvents` 的 `DeallocatePacket` 在 Rust 中由 `Vec` 所有效隐式完成；
  - `data` `length` 细节抽象为 `PeerEvent.data`（已截到实际长度）；
  - `getPacketName`（`_DEBUG` 日志）与 `RakNetInstance` 构造里的 `SetTimeoutTime`/`SetOccasionalPing`
    属真实 `RakPeer` 配置，留到阶段 2/3 的真实 `RakPeer` 实现。
- unsafe：无。新依赖：无（ADR-002 明确不引入 `rust-raknet`）。

## 5. 验收标准

- [x] 原生 `ID_*` 事件 → `NetEventCallback` 分发；`CONNECTION_REQUEST_ACCEPTED` 记录 `server_guid`
- [x] 用户包门控（status/登录/服务器）与 `createPacket→read→handle`
- [x] `callback=None` 时仅消费事件
- [x] `ID_UNCONNECTED_PONG` → 服务器列表（前缀/已存/新建/is_special/insertAtBeginning）
- [x] ping 周期 1000ms / 过期 3000ms 维护
- [x] `send` / `send_to` 的目标与 broadcast 语义（HIGH_PRIORITY / RELIABLE）
- [x] `host/connect/disconnect/announce_server/stop_ping_for_hosts/is_my_local_guid/is_probably_broken`
- [x] ADR-002 成文；fmt / clippy / test 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-net --lib` **45/45**（raknet_instance 9 项） |
| 回归 | `mc-net` 7 个既有 golden 测试全绿（本卡无 golden 变更，verify files=176） |
| ADR | `docs/rewrite/adr/ADR-002-raknet-transport.md`（已接受） |
| 后续 | PORT-NET-012 阶段 2：RakNet 协议子集（CheckSum / offline 握手 / 连接管理 / 可靠性层）+ golden |
