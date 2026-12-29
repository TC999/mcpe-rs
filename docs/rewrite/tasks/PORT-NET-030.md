---
id: PORT-NET-030
title: "RakNet 协议子集阶段 2s：ProcessOfflineNetworkPacket 交付分流（OUT_OF_BAND + 连接失败类，M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/offline.rs
  - crates/mc-net/tests/golden_offline_delivery.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/offline_delivery_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-012]
equivalence: L0
estimate: 1d
---

## 1. 目标

ADR-002 阶段 2s：移植 `ProcessOfflineNetworkPacket`（RakPeer.cpp:4149-4962）中剩余的两个离线消息分支：
`ID_OUT_OF_BAND_INTERNAL` 交付包构造（:4297-4326）与连接失败类消息分支（:4659-4710）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| OOB 基本 | - | data[0]==ID_OUT_OF_BAND_INTERNAL 且 `length < 425` | `dataLength=length-25`；guid=data[1..9]（大端 u64）；若 `data[25]==ID_ADVERTISE_SYSTEM(29)` → `[29]+data[26..26+dataLength-1]`（dataLength 字节）；否则 `[13]+data[25..25+dataLength]`（dataLength+1 字节） | L0 |
| OOB 上限 | `length >= 425` | - | None | L0 |
| OOB 短包 | `length < 25` 或 `dataLength==0` | - | 源下溢/越界 UB → Rust None（安全差异） | L0 |
| OOB 非该 ID | - | - | None | L0 |
| 连接失败类 | id ∈ {17,18,20,23,24,25,26} | - | 跳过 1+16（25 时再 +1）读 8 字节大端 guid；在 `requested_connections` 中查找首个 `action_to_take==CONNECT(1)&&system_address==addr` 并移除 | L0 |
| 找不到条目 | - | - | None；队列不变 | L0 |
| 反例 | 其他 id 或数据不足 | - | None | L0 |

## 3. 源行为笔记

- `ProcessOfflineNetworkPacket` `ID_OUT_OF_BAND_INTERNAL` 分支（RakPeer.cpp:4297-4326）：
  条件 `length < MAX_OFFLINE_DATA_LENGTH(400)+sizeof(OFFLINE_MESSAGE_DATA_ID)(16)+sizeof(MessageID)(1)+RakNetGUID::size()(8) (=425)`；
  `dataLength=length-16-8-1`；`AllocPacket(dataLength+1)`；`bs2.IgnoreBytes(1); bs2.Read(packet->guid)`；
  `if (data[16+1+8]==ID_ADVERTISE_SYSTEM)` → `packet->length--; data[0]=ID_ADVERTISE_SYSTEM;
  memcpy(packet->data+1, data+16+2+8, dataLength-1)`；否则 `data[0]=ID_OUT_OF_BAND_INTERNAL;
  memcpy(packet->data+1, data+16+1+8, dataLength)`；随后设 systemAddress/guid.systemIndex 并 AddPacketToProducer。
- `BitStream::Read(RakNetGUID&)` → `Read(outTemplateVar.g)`（BitStream.h:1537-1541）；`Read<uint64_t>` 在
  `DoEndianSwap()` 下 `ReverseBytes` → **大端**（BitStream.h:1429-1456）。
- 连接失败类分支（:4659-4710）：命中 `ID_CONNECTION_ATTEMPT_FAILED(17)`、`ID_NO_FREE_INCOMING_CONNECTIONS(20)`、
  `ID_CONNECTION_BANNED(23)`、`ID_ALREADY_CONNECTED(18)`、`ID_INVALID_PASSWORD(24)`、
  `ID_IP_RECENTLY_CONNECTED(26)`、`ID_INCOMPATIBLE_PROTOCOL_VERSION(25)`：
  `bs.IgnoreBytes(1); bs.IgnoreBytes(16); if (id==INCOMPATIBLE) IgnoreBytes(1); bs.Read(guid);`
  在 `requestedConnectionQueue` 中找 `actionToTake==RequestedConnectionStruct::CONNECT(1)` 且
  `systemAddress==systemAddress` 的项 → `RemoveAtIndex(i)`；找到 → `AllocPacket(1)`，`data[0]=data[0]`，
  投递 + `guid`；`connectionAttemptCancelled` 为 false 时无投递。
- `RakPeer::RequestedConnectionStruct`（RakPeer.h:778-799）：`enum {CONNECT=1}`。

## 4. 映射设计

- `crates/mc-net/src/raknet/offline.rs` 追加：
  - `OutOfBandDelivery { guid, is_advertise, data }` 与 `out_of_band_delivery(data) -> Option<...>`；
  - `REQUESTED_CONNECTION_CONNECT=1`、`RequestedConnection { action_to_take, system_address: SystemAddress }`、
    `ConnectionFailureDelivery { id, guid }`、`connection_attempt_failure(data, system_address, &mut Vec<RequestedConnection>) -> Option<...>`。
  复用 `BitStream::read_u64`（大端）与 `raknet_instance::SystemAddress`。
- golden：`golden_gen.cpp` 新增 `make_offline_delivery_cases()`（复刻，guid 按大端读；用 `RakNet::BitStream` 之外的
  手工移位读避免依赖其它源文件），操作程序 `oob:<hex>` / `push:<act>,<addr>` / `cf:<hex>,<addr>` / `q`；
  `net/offline_delivery_cases.json`（7 组程序）；manifest files 195 → **196**。
- 差异：
  - 源 `length < 25`（dataLength 无符号下溢）与 `dataLength==0`（读 data[25] 越界）→ Rust `None`（安全）；
  - 源 `AddPacketToProducer`/`AllocPacket`/`systemIndex`（`GetIndexFromSystemAddress`）未建模；
  - 源 `requestedConnectionQueue` 的其它字段与互斥锁未建模（本卡只建模 `actionToTake`/`systemAddress`）；
  - 源插件回调 `OnDirectSocketReceive` 未建模。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] OOB 非 advertise / advertise 两种输出（guid 按大端解析）
- [x] OOB 长度上限 425 与边界 424（dataLength=399）
- [x] OOB 短包（20/25 字节）安全 None；非 OOB id None
- [x] 连接失败类：命中首个 CONNECT 条目并移除（含 action≠1 跳过）、INCOMPATIBLE 多跳 1 字节、非列表 id/短包/地址不匹配 → None 且队列不变
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2s：ProcessOfflineNetworkPacket 的两个剩余分支 |
| golden | 新增 `net/offline_delivery_cases.json`（7 组程序）→ files=196；`golden_offline_delivery` 1/1；共 **27** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **135/135**（新增 offline 2） |
| 关键发现（golden 锁定） | guid 经 `BitStream::Read<uint64_t>` 为**大端**读取（不是 LE）；OOB advertise 分支输出长度为 dataLength（去掉首个 29 字节）；非 advertise 输出 dataLength+1 字节；`length < 425` 严格上限；连接失败类 guid 偏移在 25（或 INCOMPATIBLE 的 26）字节处 |
| confirm | `python tools/golden/verify.py` files=196 |
| 后续 | PORT-NET-031：`ProcessOfflineNetworkPacket` 的 OPEN_CONNECTION_REQUEST/REPLY 分支（握手路由）或 `RakPeer::ProcessNetworkPacket`/`RunUpdateCycle`；最后阶段 3 UDP 套接字与主循环 |
