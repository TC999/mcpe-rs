---
id: PORT-NET-014
title: "RakNet 协议子集阶段 2c：连接管理消息线格式（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/connection.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/src/raknet_instance.rs
  - crates/mc-net/tests/golden_connection.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/connection_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-013]
equivalence: L0
estimate: 2d
---

## 1. 目标

ADR-002 阶段 2c：移植源 `RakPeer.cpp` 中连接管理类消息（`LIBCAT_SECURITY==0` 构建）的线格式：
`ID_CONNECTION_REQUEST`、`ID_CONNECTION_REQUEST_ACCEPTED`、`ID_NEW_INCOMING_CONNECTION`、
`ID_DISCONNECTION_NOTIFICATION`、`ID_CONNECTED_PING` / `ID_CONNECTED_PONG`、`ID_INVALID_PASSWORD`，
以及 `ID_CONNECTION_REQUEST` 的密码校验。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| build_connection_request | - | guid/ts/password | `09 + guid(u64) + ts(u64) + 00 + [password]`（144 bit + 8*len） | L0 |
| parse_connection_request | - | 上述字节 | guid/ts/do_security/password（`data[18..]`） | L0 |
| 密码校验 | - | request + expected | 字节相等即通过（源 memcmp + 长度比较） | L1 |
| build_connection_request_accepted | - | peer 地址、systemIndex(u16)、ipList[10]、incomingTs、now | `10 + addr(7) + sysindex(2) + 10×addr(7) + u64 + u64`（96 字节 / 768 bit） | L0 |
| parse_connection_request_accepted | - | 上述字节 | external_address / system_index / 10 internal / ping / pong | L0 |
| build_new_incoming_connection | - | peer 地址、ipList[10]、sendPongTime、now | `13 + addr(7) + 10×addr(7) + u64 + u64`（94 字节） | L0 |
| parse_new_incoming_connection | - | 上述字节 | address / 10 internal / sendPingTime / sendPongTime | L0 |
| build_disconnection_notification | - | - | `[0x15]`（1 字节） | L0 |
| build_connected_ping / parse | - | Time | `00 + Time(u64)` 9 字节；parse 校验长度==9 | L0 |
| build_connected_pong / parse | - | ping/now | `03 + u64 + u64` 17 字节；parse 校验长度==17 | L0 |
| build_invalid_password / parse | - | serverGuid | `18 + u64` 9 字节（连接态包，无 OFFLINE_ID） | L0 |

## 3. 源行为笔记

- `RakPeer.cpp:4589-4616`（`LIBCAT_SECURITY==0`）：`temp.Write(ID_CONNECTION_REQUEST);
  temp.Write(GetGuidFromSystemAddress(UNASSIGNED)); temp.Write(GetTime());
  temp.Write((unsigned char)0);` 若 `outgoingPasswordLength > 0` 追加密码字节。
- `RakPeer.cpp:3095-3104` `ParseConnectionRequestPacket`：`IgnoreBytes(1); Read(guid);
  Read(incomingTimestamp); Read(doSecurity)`；`:3167-3168` password = 读指针之后到包尾，
  `:3169-3170` 长度不等或 memcmp 不等 → 发 `ID_INVALID_PASSWORD + GetGuidFromSystemAddress()`。
- `RakPeer.cpp:3188-3202` `OnConnectionRequest`：
  `Write(ID_CONNECTION_REQUEST_ACCEPTED); Write(systemAddress); Write((SystemIndex)index);
  ×10 Write(ipList[i]); Write(incomingTimestamp); Write(GetTime());`。
- `RakPeer.cpp:5631-5642` 客户端解析：`IgnoreBits(8); Read(externalID: SystemAddress);
  Read(systemIndex); ×10 Read(theirInternalSystemAddress[i]); Read(sendPingTime); Read(sendPongTime);`。
- `RakPeer.cpp:5666-5672` `ID_NEW_INCOMING_CONNECTION`：
  `Write(ID); Write(systemAddress); ×10 Write(ipList[i]); Write(sendPongTime); Write(GetTime());`；
  `:5501-5511` 客户端解析：`IgnoreBits(8); Read(bsSystemAddress); ×10 Read(internal);
  Read(sendPingTime); Read(sendPongTime);`。
- `RakPeer.cpp:3205-3219` `NotifyAndFlagForShutdown`：`temp.Write((MessageID)ID_DISCONNECTION_NOTIFICATION)`；
  `MessageID = unsigned char`（RakNetTypes.h:87）→ 1 字节。
- `RakPeer.cpp:5556-5567` `ID_CONNECTED_PING`：`IgnoreBits(8); Read(sendPingTime)`（长度 == 1+Time）；
  回 `ID_CONNECTED_PONG + sendPingTime + GetTime()`。
- `RakPeer.cpp:5539-5552` `ID_CONNECTED_PONG`：长度 == 1+2*Time；`IgnoreBits(8); Read(sendPingTime);
  Read(sendPongTime);`。
- `RakNetDefines.h:66` `MAXIMUM_NUMBER_OF_INTERNAL_IDS = 10`；`RakNetTypes.h:81`
  `typedef unsigned short SystemIndex`；SystemAddress 线格式 7 字节（PORT-NET-013）。
- `RakNetPeer.h:935` `SystemAddress ipList[MAXIMUM_NUMBER_OF_INTERNAL_IDS]`：每项按 SystemAddress 写。

## 4. 映射设计

- `crates/mc-net/src/raknet/connection.rs`（新）：
  - `MAXIMUM_NUMBER_OF_INTERNAL_IDS`；
  - `build_connection_request` / `ConnectionRequest` / `parse_connection_request` /
    `connection_request_password_ok`；
  - `build_connection_request_accepted` / `ConnectionRequestAccepted` / `parse_connection_request_accepted`；
  - `build_new_incoming_connection` / `NewIncomingConnection` / `parse_new_incoming_connection`；
  - `build_disconnection_notification`；`build_connected_ping` / `parse_connected_ping`；
    `build_connected_pong` / `parse_connected_pong`；`build_invalid_password` / `parse_invalid_password`。
- `raknet_instance::message_id` 增补 `ID_CONNECTION_REQUEST = 9`。
- golden：`golden_gen.cpp` 新增 `make_connection_cases()`（11 例）+ `net/connection_cases.json`；
  manifest files 179 → **180**。
- 差异：
  - 源 `ParseConnectionRequestPacket` 的 `LIBCAT_SECURITY==1` 分支（proof/identity/public key）
    未建模（本构建为 0）；
  - 源客户端 `ID_CONNECTION_REQUEST_ACCEPTED` 分支的 `byteSize > 1+4+2+2+16` 检查是状态前置条件
    的一部分，Rust 解析函数返回 `Option`（读失败 → None）；
  - 源 `ID_NEW_INCOMING_CONNECTION` 的 `byteSize > 1+4+2+16` 前置检查同理；
  - 可靠性层封装（RELIABLE_ORDERED 发送、ACK 等）不在本卡。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] build/parse `ID_CONNECTION_REQUEST`（含密码与空密码）
- [x] 密码校验（等值）
- [x] build/parse `ID_CONNECTION_REQUEST_ACCEPTED`（含 10 个 SystemAddress）
- [x] build/parse `ID_NEW_INCOMING_CONNECTION`
- [x] `ID_DISCONNECTION_NOTIFICATION` 单字节
- [x] `ID_CONNECTED_PING` / `ID_CONNECTED_PONG` 长度校验与字段
- [x] `ID_INVALID_PASSWORD`（连接态 `id+guid`）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_connection` **5/5 通过**（11 例）；共 **11** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **61/61**（新增 connection 4） |
| confirm | `python tools/golden/verify.py` files=180 |
| 关键锁定 | ACCEPTED 96 字节 / 768 bit；NEW_INCOMING 94 字节 / 752 bit；CONNECTION_REQUEST 18+密码；internal 零地址 = `04 ffffffff 0000` |
| 后续 | PORT-NET-015：可靠性层（Reliable/ReliableOrdered、ACK/NACK、分片、序号）或 `RakPeer` 状态机雏形；再后 UDP 套接字（阶段 3） |
