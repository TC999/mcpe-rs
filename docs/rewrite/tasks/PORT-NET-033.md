---
id: PORT-NET-033
title: "RakNet 协议子集阶段 2v：RakPeer guid/address 查询与远程系统查找（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/connection_state.rs
  - crates/mc-net/tests/golden_peer_lookup.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/peer_lookup_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-031]
equivalence: L0
estimate: 1d
---

## 1. 目标

ADR-002 阶段 2v：在 `PeerConnectionState` 上补齐 `RakPeer` 的标识互查与远程系统查找：
`GetGuidFromSystemAddress`（:2110-2128）、`GetSystemIndexFromGuid`（:2132-2153）、
`GetSystemAddressFromGuid`（:2157-2178）、`GetRemoteSystemFromSystemAddress`（:3037-3077）、
`GetRemoteSystemFromGuid`（:3079-3093）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `get_guid_from_system_address` | UNASSIGNED | 返回 `my_guid` | L0 |
| 同上 | systemIndex 合法且槽位地址相等 | 返回该槽 guid（**不检查 active**） | L0 |
| 同上 | 其他 | 全表扫描首个地址相等条目 → guid；否则 `UNASSIGNED_RAKNET_GUID` | L0 |
| `get_system_index_from_guid` | UNASSIGNED 或 == my_guid | None | L0 |
| 同上 | systemIndex 合法且槽位 guid 相等 | 返回 systemIndex（不检查 active） | L0 |
| 同上 | 其他 | 全表扫描首个 guid 相等 → index；否则 None | L0 |
| `get_system_address_from_guid` | UNASSIGNED | UNASSIGNED_SYSTEM_ADDRESS | L0 |
| 同上 | == my_guid | `internal_id`（`GetInternalID(UNASSIGNED_SYSTEM_ADDRESS)` 的 `ipList[0]`） | L0 |
| 同上 | 其他 | 快路径（不检查 active）→ 全表扫描 → 否则 UNASSIGNED | L0 |
| `get_remote_system_from_system_address(addr, nwt, onlyActive)` | UNASSIGNED | None | L0 |
| 同上 | nwt=true | `GetRemoteSystemIndex`（首个地址匹配）且 `!onlyActive \|\| isActive`；否则 None | L0 |
| 同上 | nwt=false | 扫描：地址匹配且 active 立即返回；否则记录首个地址匹配（dead），循环结束 `!onlyActive` 才返回 dead；否则 None | L0 |
| `get_remote_system_from_guid(guid, onlyActive)` | UNASSIGNED | None | L0 |
| 同上 | - | 全表扫描首个 `guid==guid && (!onlyActive \|\| isActive)` | L0 |

## 3. 源行为笔记

- `GetGuidFromSystemAddress`（:2110-2128）：`input==UNASSIGNED → return myGuid;`
  `if (input.systemIndex!=(SystemIndex)-1 && input.systemIndex<maximumNumberOfPeers && remoteSystemList[input.systemIndex].systemAddress==input) return …guid;`
  否则全表扫描 `remoteSystemList[i].systemAddress==input`（不检查 active）；无 → `UNASSIGNED_RAKNET_GUID`。
- `GetSystemIndexFromGuid`（:2132-2153）：`UNASSIGNED → (unsigned)-1`；`input==myGuid → (unsigned)-1`；快路径同结构；全表扫描；无 → `(unsigned)-1`。
- `GetSystemAddressFromGuid`（:2157-2178）：`UNASSIGNED → UNASSIGNED_SYSTEM_ADDRESS`；`input==myGuid → GetInternalID(UNASSIGNED_SYSTEM_ADDRESS)`
  （:2028-2033 `== UNASSIGNED → return ipList[index]`，index=0 → `ipList[0]`）；快路径；全表扫描；无 → UNASSIGNED。
- `GetRemoteSystemFromSystemAddress`（:3037-3077）：`UNASSIGNED → 0`；`calledFromNetworkThread` → `GetRemoteSystemIndex`（哈希查找：首个地址相等条目）
  然后 `if (onlyActive==false || isActive) return …`；否则（用户线程）扫描：地址匹配且 active → 立即返回；记录首个地址匹配 `deadConnectionIndex`；
  循环后 `if (deadConnectionIndex!=-1 && onlyActive==false) return …`；否则 0。
- `GetRemoteSystemFromGuid`（:3079-3093）：`UNASSIGNED → 0`；全表扫描 `guid==guid && (onlyActive==false || isActive)`。
- 哈希查找 `GetRemoteSystemIndex`（:3597-3606）：按 `remoteSystemLookup` 桶找 `systemAddress==sa` 的 index（本卡以顺序首个匹配建模）。

## 4. 映射设计

- `crates/mc-net/src/raknet/connection_state.rs`：
  - `PeerConnectionState` 新增字段 `my_guid: PeerGuid`、`internal_id: PeerAddress`（`new()` 置 UNASSIGNED）；
  - 新增方法 `get_guid_from_system_address / get_system_index_from_guid / get_system_address_from_guid /
    get_remote_system_from_system_address / get_remote_system_from_guid`。
- golden：`golden_gen.cpp` 新增 `make_peer_lookup_cases()`（复刻），操作程序
  `n/myg/int/slot/gfa/sfig/safg/rsa/rg`；`net/peer_lookup_cases.json`（5 组程序）；manifest files 198 → **199**。
- 差异：
  - 哈希查找简化为顺序首个匹配；`ipList[0]` 以 `internal_id` 字段建模；
  - `GetRemoteSystem`（AddressOrGUID 包装，:3029-3035）未单独建模（逻辑等价于 guid 优先调用两者之一）；
  - `remoteSystemList` 固定数组用 `Vec` 表示。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `get_guid_from_system_address`：UNASSIGNED → my_guid、快路径、全表扫描、未命中 UNASSIGNED
- [x] `get_system_index_from_guid`：UNASSIGNED/my_guid → None、快路径、扫描
- [x] `get_system_address_from_guid`：UNASSIGNED、my_guid → internal_id、快路径、扫描
- [x] `get_remote_system_from_system_address` 的 nwt/onlyActive 组合与 deadConnectionIndex 逻辑
- [x] `get_remote_system_from_guid` 的 onlyActive 与 UNASSIGNED
- [x] 不检查 active 的快路径（golden case 1/4）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2v：guid/address 互查与远程系统查找 |
| golden | 新增 `net/peer_lookup_cases.json`（5 组程序）→ files=199；`golden_peer_lookup` 1/1；共 **30** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **141/141**（本卡无新增单测，方法由 golden 锁定） |
| 关键发现（golden 锁定） | gfa/sfig/safg 快路径都**不检查 active**；`GetGuidFromSystemAddress(UNASSIGNED)` 返回 `my_guid`，`GetSystemAddressFromGuid(my_guid)` 返回 `internal_id`，`GetSystemIndexFromGuid(my_guid)` 返回 NotFound；`rsa` nwt=true 只认首个地址匹配且 onlyActive 时要求 active（不通过直接 None，不回退），用户线程路径 active 立即返回、否则记录首个 dead 且仅 `!onlyActive` 才返回 |
| confirm | `python tools/golden/verify.py` files=199 |
| 后续 | PORT-NET-034：`ProcessOfflineNetworkPacket` 的 OPEN_CONNECTION_REQUEST/REPLY 路由（握手落地）或 ProcessNetworkPacket 入口；最后阶段 3 UDP 套接字与主循环 |
