---
id: PORT-NET-031
title: "RakNet 协议子集阶段 2t：RakPeer 连接状态查询/取消（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/connection_state.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_connection_state.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/connection_state_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-030]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2t：移植 `RakPeer` 的连接状态查询/取消子集：`GetConnectionState`（RakPeer.cpp:1499-1553）、
`GetIndexFromSystemAddress(addr, calledFromNetworkThread)`（:2789-2817）、`GetIndexFromGuid`（:2819-2840）、
`GetSystemAddressFromIndex` / `GetGUIDFromIndex`（:1581-1606）、`CancelConnectionAttempt`（:1471-1495）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `get_connection_state` | AddressOrGuid | 地址非 UNASSIGNED 且命中 `requestedConnectionQueue` → `Pending`；否则按地址/guid 查 index；无 → `NotConnected`；`!isActive` → `Disconnected`；按 `connectMode` 映射：DISCONNECT_ASAP/DISCONNECT_ON_NO_ACK → Disconnecting；DISCONNECT_ASAP_SILENTLY → SilentlyDisconnecting；REQUESTED_CONNECTION/HANDLING_CONNECTION_REQUEST/UNVERIFIED_SENDER → Connecting；CONNECTED → Connected；NO_ACTION → NotConnected | L0 |
| `get_index_from_system_address` | addr, nwt | UNASSIGNED → None；快路径（systemIndex 合法 && 槽位 active && 地址相等）；nwt=true → 首个地址相等条目（不查 active）；否则先 active 后全部 | L0 |
| `get_index_from_guid` | guid | UNASSIGNED → None；快路径同上；先 active 后全部 | L0 |
| `get_system_address_from_index` / `get_guid_from_index` | index | 越界 / 非 active / 非 CONNECTED → UNASSIGNED（`U-`） | L0 |
| `cancel_connection_attempt` | addr | 移除首个地址相等的队列项 | L0 |
| 地址/guid 相等性 | - | SystemAddress 只比地址+端口（忽略 systemIndex）；RakNetGUID 只比 g | L0 |

## 3. 源行为笔记

- `SystemAddress::operator==`（RakNetTypes.cpp:131）：`port == && EqualsExcludingPort`；默认 `SystemAddress()`
  全 0 且 `systemIndex=(SystemIndex)-1`（:347-354）；`RakNetGUID::operator==` 只比 `g`（:664 之后）；
  `UNASSIGNED_RAKNET_GUID = RakNetGUID((uint64_t)-1)`（RakNetTypes.h:339）。
- `GetConnectionState`（:1499-1553）：先查 `requestedConnectionQueue` 匹配返回 `IS_PENDING`；否则
  `GetIndexFromSystemAddress(addr, false)` 或 `GetIndexFromGuid`；`-1 → IS_NOT_CONNECTED`；
  `!isActive → IS_DISCONNECTED`；`switch (connectMode)` 映射见上表，`default → IS_NOT_CONNECTED`。
- `GetIndexFromSystemAddress`（:2789-2817）：`UNASSIGNED → -1`；快路径 `systemIndex!=(SystemIndex)-1 &&
  systemIndex<maximumNumberOfPeers && list[systemIndex].systemAddress==addr && isActive`；
  `calledFromNetworkThread → GetRemoteSystemIndex(addr)`（哈希表查找，:3597-3606：返回首个地址相等的条目，**不检查 active**）；
  否则先扫 active 再扫全部。
- `GetIndexFromGuid`（:2819-2840）：同结构，用 `guid` 比较。
- `GetSystemAddressFromIndex`/`GetGUIDFromIndex`（:1581-1606）：`index>=0 && index<maximumNumberOfPeers &&
  isActive && connectMode==CONNECTED` 才返回地址/guid，否则返回 `UNASSIGNED_*`。
- `CancelConnectionAttempt`（:1471-1495）：顺序遍历 `requestedConnectionQueue`，首个 `systemAddress==target` 删除后 break。
- `ConnectionState` 枚举（RakNetTypes.h:57-75）：0 Pending、1 Connecting、2 Connected、3 Disconnecting、
  4 SilentlyDisconnecting、5 Disconnected、6 NotConnected；`ConnectMode`（RakPeer.h:644）：0 NO_ACTION…7 CONNECTED。

## 4. 映射设计

- `crates/mc-net/src/raknet/connection_state.rs`（新）：
  - `SYSTEM_INDEX_NONE = 0xFFFF`；`ConnectionState`、`ConnectMode`（`from_u8`）；
  - `PeerAddress`（`operator==` 只比地址+端口；`unassigned()`）；`PeerGuid`（}`==` 只比 g；`unassigned()`）；
  - `RemoteSystem { system_address, guid, is_active, connect_mode }`；`AddressOrGuid { from_address/from_guid }`；
  - `PeerConnectionState { remote_systems, requested_connection_queue }`：`new / get_connection_state /
    get_index_from_system_address / get_index_from_guid / get_system_address_from_index / get_guid_from_index /
    cancel_connection_attempt`。
- golden：`golden_gen.cpp` 新增 `make_connection_state_cases()`（复刻），操作程序
  `n/slot/rq/gc/ga/gg/sa/gi/ca`；`net/connection_state_cases.json`（7 组程序）；manifest files 196 → **197**。
- 差异：
  - `SystemAddress`/`RakNetGUID` 在 raknet_instance/offline 等模块中另有简化模型（不含 systemIndex），
    本卡使用模块内 `PeerAddress`/`PeerGuid`（含 systemIndex），不修改既有类型；
  - `GetRemoteSystemIndex` 哈希表结构简化为按索引顺序找首个匹配（语义等价）；
  - `remoteSystemList` 以 `Vec` 长度代表 `maximumNumberOfPeers`（源为固定数组 + 独立计数）；
  - `AddressOrGUID` 的 `IsUndefined`/`GetSystemIndex` 辅助未建模（未用到）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 地址/guid 两条路径的 `get_connection_state`
- [x] `!isActive → Disconnected`；7 种 connectMode 映射 + default → NotConnected
- [x] `IS_PENDING` 优先于 remoteSystem 查询；取消后恢复
- [x] 索引查找快路径/网络线程路径（不查 active）/用户路径（先 active 后全部）与 UNASSIGNED → None
- [x] `GetSystemAddressFromIndex`/`GetGUIDFromIndex` 的 CONNECTED 限制与越界
- [x] `CancelConnectionAttempt` 移除首个匹配
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2t：RakPeer 连接状态查询/取消 |
| golden | 新增 `net/connection_state_cases.json`（7 组程序）→ files=197；`golden_connection_state` 1/1；共 **28** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **138/138**（新增 connection_state 3） |
| 关键发现（golden 锁定） | `IS_PENDING` 优先于 remoteSystem 查询（先查 requestedConnectionQueue）；`!isActive → IS_DISCONNECTED`（不是 NOT_CONNECTED）；UNVERIFIED_SENDER/HANDLING_CONNECTION_REQUEST 都映射 Connecting；NO_ACTION → NotConnected；网络线程查找不检查 active；`GetSystemAddressFromIndex`/`GetGUIDFromIndex` 仅 CONNECTED 且 active 返回；RakNetGUID 相等只比 g（systemIndex 不参与） |
| confirm | `python tools/golden/verify.py` files=197 |
| 后续 | PORT-NET-032：`ProcessOfflineNetworkPacket` 的 OPEN_CONNECTION_REQUEST/REPLY 路由 或 `RakPeer::RunUpdateCycle`（请求连接超时/重发）；最后阶段 3 UDP 套接字与主循环 |
