---
id: PORT-NET-036
title: "RakNet 协议子集阶段 2y：ID_CONNECTION_REQUEST 解析与 CONNECTION_REQUEST_ACCEPTED 应答（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/connection_request.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_connection_request.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/connection_request_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-013]
equivalence: L0
estimate: 1d
---

## 1. 目标

ADR-002 阶段 2y：移植 `ParseConnectionRequestPacket`（RakPeer.cpp:3095-3186，`LIBCAT_SECURITY==0` 路径）与
`OnConnectionRequest`（:3188-3202）：密码校验（`incomingPassword`）、`ID_INVALID_PASSWORD` /
`ID_CONNECTION_REQUEST_ACCEPTED` 应答报文与 `connectMode` 迁移。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 解析 | 数据长度不足 | None | L0 |
| 字段读取 | - | 跳过 id(1)；读 guid(8 BE)；读 incomingTimestamp(8 BE)；读 doSecurity(1，安全层关闭时忽略)；password = 剩余字节 | L0 |
| 密码不匹配 | `incoming.len() != password.len()` 或内容不等 | `new_connect_mode = DISCONNECT_ASAP_SILENTLY(2)`；应答 `ID_INVALID_PASSWORD(24) + my_guid(u64 BE)` | L0 |
| 密码匹配 | - | `new_connect_mode = HANDLING_CONNECTION_REQUEST(5)`；应答 `ID_CONNECTION_REQUEST_ACCEPTED(16) + systemAddress(7B) + systemIndex(u16 BE) + ipList[10](各 7B) + incomingTimestamp(u64 BE) + now(u64 BE)` | L0 |
| 应答长度 | - | 1 + 7 + 2 + 70 + 8 + 8 = 96 字节 | L0 |
| ipList 条目 | - | 自定义 SystemAddress 值写入（`write_system_address` 格式） | L0 |

## 3. 源行为笔记

- `ParseConnectionRequestPacket`（:3095-3186）：`bs.IgnoreBytes(1)`；`RakNetGUID guid; bs.Read(guid)` →
  `Read(g)`（大端 u64，BitStream.h:1537-1541）；`bs.Read(incomingTimestamp)`（Time=u64 → 大端）；
  `bs.Read(doSecurity)`（1 字节）；`password = data + BITS_TO_BYTES(GetReadOffset())`，
  `passwordLength = byteSize - 同值`；
  `if (incomingPasswordLength != passwordLength || memcmp(password, incomingPassword, incomingPasswordLength) != 0)` →
  写 `ID_INVALID_PASSWORD` + `GetGuidFromSystemAddress(UNASSIGNED_SYSTEM_ADDRESS)`（= myGuid），
  `remoteSystem->connectMode = DISCONNECT_ASAP_SILENTLY`，return；否则
  `connectMode = HANDLING_CONNECTION_REQUEST` 并 `OnConnectionRequest(remoteSystem, incomingTimestamp)`。
- `OnConnectionRequest`（:3188-3202）：`ID_CONNECTION_REQUEST_ACCEPTED` + `Write(remoteSystem->systemAddress)` +
  `Write((SystemIndex)GetIndexFromSystemAddress(addr, true))`（u16）+ 循环 `MAXIMUM_NUMBER_OF_INTERNAL_IDS(10)` 次
  `Write(ipList[i])` + `Write(incomingTimestamp)` + `Write(RakNet::GetTime())`。
- `MAXIMUM_NUMBER_OF_INTERNAL_IDS = 10`（RakNetDefines.h:66）；`ID_INVALID_PASSWORD = 24`、
  `ID_CONNECTION_REQUEST_ACCEPTED = 16`（MessageIdentifiers.h 枚举）。
- `BitStream::Write(SystemAddress)` 每地址 7 字节（ipVersion(1) + ~addr 4 + 端口 2，`write_system_address` 已移植）。

## 4. 映射设计

- `crates/mc-net/src/raknet/connection_request.rs`（新）：
  - `MAXIMUM_NUMBER_OF_INTERNAL_IDS = 10`；
  - `ConnectionRequestResult { incoming_timestamp, invalid_password, new_connect_mode, reply }`；
  - `on_connection_request(system_address, system_index, ip_list, incoming_timestamp, now) -> Vec<u8>`；
  - `parse_connection_request_packet(data, incoming_password, my_guid, system_address, system_index, ip_list, now) -> Option<ConnectionRequestResult>`。
- golden：`golden_gen.cpp` 新增 `make_connection_request_cases()`（复刻，`mhsk_write_sysaddr`/`BitStream`），
  操作程序 `cfg/ipl/cr`；`net/connection_request_cases.json`（6 组程序）；manifest files 201 → **202**。
- 差异：
  - `LIBCAT_SECURITY==1` 的 proof/client key 分支未建模（本构建关闭）；
  - 源 `SendImmediate` 的 socket/队列发送未建模（返回报文）；
  - `OnConnectionRequest` 的 `RakAssert(systemIndex != 65535)` 未断言；
  - `remoteSystem` 对象本身不在函数内修改（由调用方设置 connectMode，见 golden mode 输出）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 空密码接受路径：mode 5、96 字节应答、系统地址/systemIndex/ipList/时间戳/now 布局正确
- [x] 密码长度不符与内容不符 → invalid（mode 2、`ID_INVALID_PASSWORD + my_guid`）
- [x] 密码匹配 → accepted
- [x] ipList 自定义条目写入（7 字节地址格式）
- [x] 数据不足 → None
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2y：CONNECTION_REQUEST 解析与 ACCEPTED 应答 |
| golden | 新增 `net/connection_request_cases.json`（6 组程序）→ files=202；`golden_connection_request` 1/1；共 **33** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **148/148**（新增 connection_request 2） |
| 关键发现（golden 锁定） | 每个 SystemAddress 线上为 7 字节（ipVersion 4 + ~addr 4 + 端口 BE 2）；ACCEPTED 应答固定 96 字节；`guid`/`incomingTimestamp` 均大端 u64；密码比较按长度+内容；`ID_INVALID_PASSWORD` 应答只有 id + myGuid（9 字节） |
| confirm | `python tools/golden/verify.py` files=202 |
| 后续 | PORT-NET-037：`ProcessNetworkPacket` 的 CONNECTED 迁移/`NewIncomingConnection` 处理 或 阶段 3 UDP 套接字 + 主循环接线 |
