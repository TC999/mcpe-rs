---
id: PORT-NET-013
title: "RakNet 协议子集阶段 2b：offline 握手 OPEN_CONNECTION 线格式（M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/offline_handshake.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/src/raknet_instance.rs
  - crates/mc-net/tests/golden_handshake.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/handshake_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-012]
equivalence: L0
estimate: 2d
---

## 1. 目标

ADR-002 阶段 2b 第一块：移植 `ProcessOfflineNetworkPacket` 中 `OPEN_CONNECTION` 握手的
线格式编解码（`LIBCAT_SECURITY==0`、`RAKNET_SUPPORT_IPV6==0` 构建）：
`SystemAddress` 位流写/读、服务端 REQUEST_1 → REPLY_1/INCOMPATIBLE、
客户端 REPLY_1 解析与 REQUEST_2 构造、服务端 REQUEST_2 解析与各类应答、
客户端 REPLY_2 解析、失败类包的 guid 读取。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| SystemAddress 写 | - | ipv4（ip, port） | `04` + `~sin_addr.s_addr`（LE 内存序 4B）+ `sin_port`（网络序 2B） | L0 |
| SystemAddress 读 | - | 上述字节 | 还原 ip/port；`ipVersion != 4` → None | L0 |
| REQUEST_1 → REPLY_1 | `id==5 && len > 17` 且 `proto==5` | 数据、serverGuid | `06` + OFFLINE_ID + serverGuid + `00` + u16(len+28) | L0 |
| REQUEST_1 → INCOMPATIBLE | `id==5 && len > 17` 且 `proto!=5` | - | `19` + `05` + OFFLINE_ID + serverGuid（版本写本地 5） | L0 |
| REQUEST_1 不匹配 | `len <= 17` 或 id 非 5 | - | None | L0 |
| parse_reply_1 | - | `06` + OFFLINE_ID + guid(u64) + hasSec(u8) + [cookie u32] + mtu(u16) | 字段还原 | L0 |
| build_request_2 | - | reply1、serverAddress、clientGuid | `07` + OFFLINE_ID + [cookie u32 + `00`] + addr + mtu(u16) + guid(u64) | L0 |
| parse_request_2 | - | 上述字节 | bindingAddress / mtu / guid | L0 |
| outcome 判定 | in_use 标志 | ip/guid/同未验证项 | 0 Allow；1 DuplicateRequest；2/3/4 AlreadyConnected | L1 |
| REQUEST_2 → REPLY_2 | Allow 且 allow && !recent | - | `08` + OFFLINE_ID + serverGuid + senderAddr + mtu(u16) + bool(false)(1 bit)（273 bit，35 字节） | L0 |
| REQUEST_2 → REPLY_2（重复请求） | outcome=1 | - | 与上面同一应答字节 | L0 |
| REQUEST_2 → ALREADY_CONNECTED | outcome≠0 | - | `12` + OFFLINE_ID + request.guid | L0 |
| REQUEST_2 → NO_FREE | `!allow` | - | `14` + OFFLINE_ID + guid | L0 |
| REQUEST_2 → IP_RECENTLY | `recent` | - | `1a` + OFFLINE_ID + guid | L0 |
| parse_reply_2 | - | `08` + OFFLINE_ID + guid + addr + mtu(u16) + bool(1 bit) | guid/bindingAddress/mtu/doSecurity | L0 |
| error_packet_guid | - | `{17,20,23,18,24,26,25}` 之一 | 跳过 id+16（兼容版本额外 1 字节）后读 guid；其他 id → None | L0 |

## 3. 源行为笔记

- `RakNetVersion.h:8`：`RAKNET_PROTOCOL_VERSION 5`；`CCRakNetSlidingWindow.h:41` `UDP_HEADER_SIZE 28`；
  `NativeFeatureIncludes.h:42` `LIBCAT_SECURITY 0`；`RakNetDefines.h:119` `RAKNET_SUPPORT_IPV6 0`。
- `BitStream.h:1128-1146` `Write(SystemAddress)`：`Write(GetIPVersion())`（AF_INET → 4）；
  `binaryAddress = ~sin_addr.s_addr; WriteBits(&binaryAddress, 32, true)`（不换端序）；
  `p = GetPortNetworkOrder(); WriteBits(&p, 16, true)`。
  `Read(SystemAddress)`（:1480-1503）：读 ipVersion；4 → 读 4 字节 → `sin_addr = ~binaryAddress`；
  读 2 字节 sin_port；`debugPort = ntohs(sin_port)`；非 4 且 IPv6 未启用 → false。
- `RakPeer.cpp:4711-4765` REQUEST_1：`id==5 && length > 1+16`；`remoteProtocol=data[17]`；
  不等版本 → `ID_INCOMPATIBLE_PROTOCOL_VERSION + (uchar)RAKNET_PROTOCOL_VERSION + OFFLINE_ID + serverGuid`；
  否则 `ID_OPEN_CONNECTION_REPLY_1 + OFFLINE_ID + serverGuid + (uchar)0 + (uint16)(length+28)`。
- `RakPeer.cpp:4327-4454` REPLY_1 处理：`IgnoreBytes(1+16); Read(serverGuid); Read(hasSec);
  if (hasSec) Read(cookie);` 构造 `REQUEST_2`：id + OFFLINE_ID + [cookie] + [0x00 challenge 占位] +
  rcs->systemAddress + mtu(u16) + 本机 guid（mtu 取自 REPLY_1）。
- `RakPeer.cpp:4766-4956` REQUEST_2 处理：`IgnoreBytes(1+16);`（无安全层不读 cookie）
  `Read(bindingAddress); Read(mtu); Read(guid);` → outcome 判定（:4823-4862）→
  `bsAnswer = REPLY_2 + OFFLINE_ID + serverGuid + systemAddress + mtu + requiresSecurityOfThisClient(1 bit)`；
  outcome==1 直接回 bsAnswer；outcome≠0 → `ID_ALREADY_CONNECTED + OFFLINE_ID + guid`；
  !AllowIncomingConnections → `ID_NO_FREE_INCOMING_CONNECTIONS + OFFLINE_ID + guid`；
  thisIPConnectedRecently → `ID_IP_RECENTLY_CONNECTED + OFFLINE_ID + guid`；否则回 bsAnswer。
- `RakPeer.cpp:4455-4474` REPLY_2 解析：`IgnoreBytes(1+16); Read(guid); Read(bindingAddress);
  Read(mtu); Read(doSecurity: bool)`（bool 1 bit）。
- `RakPeer.cpp:4659-4709` 失败类包：`{ID_CONNECTION_ATTEMPT_FAILED(17), NO_FREE(20), BANNED(23),
  ALREADY_CONNECTED(18), INVALID_PASSWORD(24), IP_RECENTLY_CONNECTED(26),
  INCOMPATIBLE_PROTOCOL_VERSION(25)}`：跳过 1 + 16（+1，若 incompatible）后 `Read(guid)`。
- `MessageIdentifiers.h`：`ID_INVALID_PASSWORD = 24`（新增到 `message_id`）。

## 4. 映射设计

- `crates/mc-net/src/raknet/offline_handshake.rs`（新）：
  - 常量 `RAKNET_PROTOCOL_VERSION`、`UDP_HEADER_SIZE`；
  - `write_system_address` / `read_system_address`（约定 `SystemAddress.binary_address` 为
    `sin_addr.s_addr` 的 LE 主机值：127.0.0.1 = `0x0100_007F`；`port` 主机序）；
  - `handle_open_connection_request_1`；`Reply1` / `parse_reply_1` / `build_request_2`；
    `Request2` / `parse_request_2`；`Request2Outcome` / `request_2_outcome` /
    `handle_open_connection_request_2`；`Reply2` / `parse_reply_2`；`error_packet_guid`。
- `raknet_instance::message_id` 增补 `ID_INVALID_PASSWORD = 24`。
- golden：`golden_gen.cpp` 新增 `make_handshake_cases()`（20 例）+ `net/handshake_cases.json`；
  manifest files 178 → **179**。
- 差异：
  - 源对 REPLY_1/REPLY_2 解析未做 id/长度校验（读失败只是 `b=false` 的 assert），Rust 返回 `Option`；
  - 安全层（`LIBCAT_SECURITY==1`）与 IPv6（`RAKNET_SUPPORT_IPV6==1`）路径未建模（本构建均为 0）；
  - 源 REQUEST_2 处理中的 remote system list 变更（AssignSystemAddressToRemoteSystemList、
    CookieJar、插件回调）不在本卡（真实 `RakPeer` 状态机阶段）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] SystemAddress 线格式往返与字节布局（04 + ~ip + port BE）
- [x] REQUEST_1 → REPLY_1 / INCOMPATIBLE / 不匹配
- [x] REPLY_1 解析（含 security cookie 分支）与 REQUEST_2 构造（含 security 占位 0 字节）
- [x] REQUEST_2 解析与 5 种应答（REPLY_2 / duplicate / already / no-free / recently）
- [x] REPLY_2 解析（1-bit bool 尾部）
- [x] 失败类包 guid（含 incompatible 额外版本字节）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_handshake` **6/6 通过**（20 例：request1 5、reply1_parse 2、build_request2 2、request2_reply 5、reply2_parse 2、error_guid 4）；共 **10** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **57/57**（新增 offline_handshake 5） |
| confirm | `python tools/golden/verify.py` files=179 |
| 关键字节 | 127.0.0.1 = `04 80 ff ff fe 4a bc`（~ip + 19132 BE）；REPLY_2 = 35 字节 / 273 bit（末尾 bool 1 bit） |
| 后续 | PORT-NET-014：连接管理事件（ID_CONNECTION_REQUEST / ACCEPTED / NEW_INCOMING_CONNECTION 等）与真实 `RakPeer` 状态机雏形；再后可靠性层与 UDP |
