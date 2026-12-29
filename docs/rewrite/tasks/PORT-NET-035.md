---
id: PORT-NET-035
title: "RakNet 协议子集阶段 2x：AssignSystemAddressToRemoteSystemList 槽位分配（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/connection_state.rs
  - crates/mc-net/src/raknet/offline_handshake.rs
  - crates/mc-net/tests/golden_connection_state.rs
  - crates/mc-net/tests/golden_peer_lookup.rs
  - crates/mc-net/tests/golden_request2_route.rs
  - crates/mc-net/tests/golden_assign_slot.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/assign_slot_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-031, PORT-NET-034]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2x：移植 `RakPeer::AssignSystemAddressToRemoteSystemList`（RakPeer.cpp:3243-3435）的状态子集：
`limitConnectionFrequencyFromTheSameIP` 检查（:3252-3272）与空闲槽位分配（:3277-3431）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 频率限制 | `limit=true && !loopback` 且存在 active 槽位 `binary_address` 相等（忽略端口）、`time >= connectionTime && time - connectionTime < 100` | `this_ip_connected_recently=true`，返回 None；不改槽位 | L0 |
| 边界 | `time == connectionTime + 100` | 不限制（`< 100` 严格） | L0 |
| now < connectionTime | - | 不限制（回绕不触发） | L0 |
| limit=false / loopback=true | - | 跳过限制 | L0 |
| 分配成功 | 首个 `is_active==false` 槽位 | 设置 system_address/guid/is_active=true/`mtu_size=max(576, incoming_mtu)`/connect_mode/`connection_time=time`；返回 `Some(index)`、recent=false | L0 |
| 无空闲槽 | 全部 active | 返回 None、recent=false | L0 |
| 小 MTU | incoming < 576 | mtu_size 保持 576 | L0 |

## 3. 源行为笔记

- `AssignSystemAddressToRemoteSystemList`（:3243-3435）：`RakNet::TimeMS time = RakNet::GetTimeMS();`
  `if (limitConnectionFrequencyFromTheSameIP) { if (IsLoopbackAddress(systemAddress,false)==false) { 遍历 active 槽位：
  remoteSystemList[i].isActive && systemAddress.EqualsExcludingPort(systemAddress) && time >= connectionTime &&
  time - connectionTime < 100 → *thisIPConnectedRecently=true; return 0; } }`。
- `*thisIPConnectedRecently=false; for (assignedIndex=0; assignedIndex<maximumNumberOfPeers; assignedIndex++) {
  if (!remoteSystemList[assignedIndex].isActive) { …ReferenceRemoteSystem(systemAddress, assignedIndex);
  remoteSystem->MTUSize=defaultMTUSize; remoteSystem->guid=guid; isActive=true;
  if (incomingMTU > MTUSize) MTUSize=incomingMTU; Reset/SetSplitMessageProgressInterval/SetUnreliableTimeout/SetTimeoutTime;
  AddToActiveSystemList; socket 绑定选择（长分支）; ping 数组初始化; connectMode=connectionMode;
  lowestPing=65535; nextPingTime=0; weInitiatedTheConnection=false; connectionTime=time;
  myExternalSystemAddress=UNASSIGNED; lastReliableSend=time; return remoteSystem; } } return 0;`。
- `defaultMTUSize = mtuSizes[2] = 576`（:92-96、:199）；`connectionTime: RakNet::Time`（u64，赋值来自 u32 time）。
- `IsLoopbackAddress`（:3691-3713）：匹配 `ipList`/`firstExternalID`（本卡以 `is_loopback` 参数传入）；
  `EqualsExcludingPort`：只比较地址（忽略端口）。

## 4. 映射设计

- `crates/mc-net/src/raknet/connection_state.rs`：
  - `RemoteSystem` 新增字段 `connection_time: u64`、`mtu_size: i32`（`Default` 为 0）；
  - 新增 `AssignmentResult { assigned_index: Option<usize>, this_ip_connected_recently: bool }`；
  - `PeerConnectionState::assign_system_address_to_remote_system_list(system_address, connect_mode, guid, incoming_mtu, limit_connection_frequency_from_the_same_ip, is_loopback, now_ms)`；
  - 同步更新 `offline_handshake.rs` 测试与 3 个既有 golden 测试中的 `RemoteSystem` 结构字面量（补 `..Default::default()`）。
- golden：`golden_gen.cpp` 新增 `make_assign_slot_cases()`（复刻），操作程序 `n/slot/as/s`；
  `net/assign_slot_cases.json`（7 组程序）；manifest files 200 → **201**。
- 差异：
  - socket 绑定/线程/`ReferenceRemoteSystem` 哈希维护/`reliabilityLayer.Reset` 等未建模；
  - `IsLoopbackAddress` 以 `is_loopback` 参数传入（不建模 ipList/firstExternalID）；
  - `AddToActiveSystemList`/ping 数组等字段未建模。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 频率限制触发（同 IP 不同端口 + 100ms 内）→ None + recent=true，槽位不变
- [x] `time == connectionTime + 100` 不触发；`time < connectionTime` 不触发
- [x] limit=false、loopback=true 跳过限制
- [x] 分配首个空闲槽并设置全部字段（含 mtu=max(576,incoming)）
- [x] 无空闲槽 → None、recent=false
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2x：AssignSystemAddressToRemoteSystemList 状态子集 |
| golden | 新增 `net/assign_slot_cases.json`（7 组程序）→ files=201；`golden_assign_slot` 1/1；共 **32** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **146/146**（新增 assign_slot 3） |
| 关键发现（golden 锁定） | 频率限制按 `binary_address`（忽略端口）比较且要求 active；`time - connectionTime < 100` 严格；`time < connectionTime` 不触发；`mtu_size = max(576, incoming)`；无空槽返回 None 且 recent=false；slot 的 `connect_mode` 设为传入模式（6=UNVERIFIED_SENDER） |
| confirm | `python tools/golden/verify.py` files=201 |
| 后续 | PORT-NET-036：服务端 CONNECTION_REQUEST（`ParseConnectionRequestPacket`/`HandleConnectionRequest`）或 `ProcessNetworkPacket` 入口 / 阶段 3 UDP 套接字接线 |
