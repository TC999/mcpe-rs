---
id: PORT-NET-034
title: "RakNet 协议子集阶段 2w：REQUEST_2 服务端路由（状态接线，M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/offline_handshake.rs
  - crates/mc-net/tests/golden_request2_route.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/request2_route_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-013, PORT-NET-031, PORT-NET-033]
equivalence: L0
estimate: 1d
---

## 1. 目标

ADR-002 阶段 2w：把 `ProcessOfflineNetworkPacket` 的 `ID_OPEN_CONNECTION_REQUEST_2` 分支（RakPeer.cpp:4766-4956）
接到连接状态模型上：`resolve_request_2(data, peer, sender, allow_incoming, this_ip_connected_recently)`，
复用 `parse_request_2`（PORT-NET-013）、`PeerConnectionState` 的远程系统查找（PORT-NET-033）、
`request_2_outcome` 与 `handle_open_connection_request_2`（PORT-NET-013）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 解析失败 | 非 REQUEST_2 报文 | None | L0 |
| `IPAddrInUse` | `get_remote_system_from_system_address(sender, nwt=true, only_active=true)` | 仅 active 且首地址匹配 → true | L0 |
| `GUIDInUse` | `get_remote_system_from_guid(guid, only_active=true)` | 仅 active 匹配 → true | L0 |
| outcome 0 | `!IPInUse && !GUIDInUse` | 允许；`!allow` → `ID_NO_FREE_INCOMING_CONNECTIONS`；`recent` → `ID_IP_RECENTLY_CONNECTED`；否则 `REPLY_2`（guid=my_guid、sender、mtu、security=0） | L0 |
| outcome 1 | 两者皆 true 且同槽位 且 `connectMode == UNVERIFIED_SENDER` | 重发 `REPLY_2` | L0 |
| outcome 2 | 两者皆 true 其余情况 | `ID_ALREADY_CONNECTED + OFFLINE_ID + request.guid` | L0 |
| outcome 3 | `!IPInUse && GUIDInUse` | `ID_ALREADY_CONNECTED` | L0 |
| outcome 4 | `IPInUse && !GUIDInUse` | `ID_ALREADY_CONNECTED` | L0 |
| inactive 槽位 | 地址/guid 匹配但 `is_active=false` | 两个查找 onlyActive=true 均不返回 → outcome 0 | L0 |

## 3. 源行为笔记

- `ProcessOfflineNetworkPacket` `ID_OPEN_CONNECTION_REQUEST_2`（:4766-4956，`LIBCAT_SECURITY==0` 路径）：
  `bs.IgnoreBytes(1); bs.IgnoreBytes(16); bs.Read(bindingAddress); bs.Read(mtu); bs.Read(guid);`
  `rssFromSA = GetRemoteSystemFromSystemAddress(systemAddress, true, true)`；`IPAddrInUse = rssFromSA != 0 && rssFromSA->isActive`；
  `rssFromGuid = GetRemoteSystemFromGUID(guid, true)`；`GUIDInUse = rssFromGuid != 0 && rssFromGuid->isActive`；
  outcome：两者皆 true → 同条目且 `connectMode==UNVERIFIED_SENDER` ? 1 : 2；仅 GUID → 3；仅 IP → 4；否则 0。
- 应答：`bsAnswer` = `ID_OPEN_CONNECTION_REPLY_2 + OFFLINE_ID + GetGuidFromSystemAddress(UNASSIGNED) + systemAddress + mtu + requiresSecurityOfThisClient(false)`；
  outcome==1 → 发 `bsAnswer`；outcome!=0 → `ID_ALREADY_CONNECTED + OFFLINE_ID + guid`；
  `!AllowIncomingConnections()` → `ID_NO_FREE_INCOMING_CONNECTIONS + OFFLINE_ID + guid`；
  `thisIPConnectedRecently` → `ID_IP_RECENTLY_CONNECTED + OFFLINE_ID + guid`；否则（允许）发 `bsAnswer`。
- `GetRemoteSystemFromSystemAddress(..., calledFromNetworkThread=true, onlyActive=true)` 与
  `GetRemoteSystemFromGUID(guid, true)` 语义见 PORT-NET-033（:3037-3093）。

## 4. 映射设计

- `crates/mc-net/src/raknet/offline_handshake.rs` 追加：
  - `Request2Resolution { outcome: u8, reply: Vec<u8> }`；
  - `resolve_request_2(data, peer: &PeerConnectionState, sender: SystemAddress, allow_incoming_connections, this_ip_connected_recently) -> Option<Request2Resolution>`。
- golden：`golden_gen.cpp` 新增 `make_request2_route_cases()`（复用 `MPlState` 查找与 `mhsk_request2_reply` 应答构造，
  `mhsk_write_sysaddr` 构造请求），操作程序 `n/myg/slot/r2`；`net/request2_route_cases.json`（7 组程序）；
  manifest files 199 → **200**。
- 差异：
  - `AssignSystemAddressToRemoteSystemList`（分配 remoteSystem 槽位、设置 `thisIPConnectedRecently`）不在本卡，
    `this_ip_connected_recently` 由调用方传入；
  - `sender` 的 `systemIndex` 以 `SYSTEM_INDEX_NONE` 建模（nwt 查找不依赖它）；
  - 安全层（`LIBCAT_SECURITY`）分支未建模；插件回调/`SendTo` 未建模（返回应答字节）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] outcome 0 的三种应答（REPLY_2 / NO_FREE / IP_RECENTLY_CONNECTED）与 REPLY_2 字段（server guid/mtu/sender/security=0）
- [x] outcome 1（同槽位 UNVERIFIED_SENDER → REPLY_2）与 outcome 2（同槽位 CONNECTED → ALREADY_CONNECTED）
- [x] outcome 3（仅 GUID）与 outcome 4（仅 IP）→ ALREADY_CONNECTED + request.guid
- [x] inactive 槽位不构成 in-use（outcome 0）
- [x] 非法报文 → None
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2w：REQUEST_2 服务端路由状态接线 |
| golden | 新增 `net/request2_route_cases.json`（7 组程序）→ files=200；`golden_request2_route` 1/1；共 **31** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **143/143**（新增 request2_resolve 2） |
| 关键发现（golden 锁定） | `GetRemoteSystemFromSystemAddress(sender, nwt=true, onlyActive=true)` 与 `GetRemoteSystemFromGUID(guid, onlyActive=true)` 都只认 active 条目 → inactive 槽位 → outcome 0；outcome 1 要求同槽位且 connectMode==UNVERIFIED_SENDER(6)，同槽位其他模式 → 2；REPLY_2 载荷为 `08 + offline16 + serverGuid + sender(sysaddr) + mtu + bool`（末位 1 bit 补齐）；ALREADY_CONNECTED/NO_FREE/IP_RECENTLY 为 `id + offline16 + request.guid` |
| confirm | `python tools/golden/verify.py` files=200 |
| 后续 | PORT-NET-035：`AssignSystemAddressToRemoteSystemList` / 服务端接入分配（`thisIPConnectedRecently` 等）或 `ProcessNetworkPacket` 入口/阶段 3 UDP 套接字接线 |
