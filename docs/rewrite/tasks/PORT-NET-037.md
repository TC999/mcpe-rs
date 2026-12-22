---
id: PORT-NET-037
title: "RakNet 协议子集阶段 2z：ID_CONNECTION_REQUEST_ACCEPTED 客户端处理（OnConnectedPong + NEW_INCOMING_CONNECTION，M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/connection_accepted.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_connection_accepted.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/connection_accepted_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-013, PORT-NET-031]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2z：移植 `ProcessNetworkPacket` 的 `ID_CONNECTION_REQUEST_ACCEPTED` 分支（RakPeer.cpp:5606-5699），
以及其调用的 `OnConnectedPong`（:4008-4032）与 `PingInternal`（:3728-3741）报文构造。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 长度不足 | `byteSize <= 25`（`1+4+2+2+16`） | None（源 `RakAssert(0)` 丢弃） | L0 |
| allow 判定 | mode ∈ {HANDLING_CONNECTION_REQUEST, REQUESTED_CONNECTION} 或 `allowConnectionResponseIPMigration` | allowed=true；否则 allowed=false（忽略、不投递不发送） | L0 |
| alreadyConnected | `mode == HANDLING_CONNECTION_REQUEST` | true（否则 false） | L0 |
| 解析（allow 时） | 跳过 1 字节 id；读 externalID(sysaddr)；读 systemIndex(u16 BE)；读 `theirInternalSystemAddress[10]`；读 sendPingTime(u64 BE)、sendPongTime(u64 BE) | 结果字段 | L0 |
| OnConnectedPong | ping = `time > sendPingTime ? time - sendPingTime : 0`；`pingTime=(u16)ping`；`clockDifferential = sendPongTime - (time/2 + sendPingTime/2)`；`lowestPing==0xFFFF || (int)lowestPing > (int)ping` → `lowestPing=(u16)ping`；`writeIndex=(writeIndex+1)%5` | PingTracker 更新（初始 pingTime=65535、lowestPing=65535） | L0 |
| 应答 | allow 时 | new_connect_mode=Connected；producer 包=原数据；out `ID_NEW_INCOMING_CONNECTION(19) + systemAddress(7B) + ipList[10](各7B) + sendPongTime(u64 BE) + now(u64 BE)`（94 字节）；`!alreadyConnected` 时另发 `ID_CONNECTED_PING(0) + now(u64 BE)`（9 字节） | L0 |

## 3. 源行为笔记

- `ProcessNetworkPacket`（:5606-5699）：`if (byteSize > sizeof(MessageID)+sizeof(unsigned int)+sizeof(unsigned short)+sizeof(SystemIndex)+sizeof(RakNet::Time)*2)`；
  `allowConnection = (mode==HANDLING_CONNECTION_REQUEST || mode==REQUESTED_CONNECTION || allowConnectionResponseIPMigration)`；
  `alreadyConnected = (mode==HANDLING_CONNECTION_REQUEST)`；allow 时 `inBitStream.IgnoreBits(8); Read(externalID); Read(systemIndex); for 10: Read(theirInternalSystemAddress[i]); Read(sendPingTime); Read(sendPongTime); OnConnectedPong(...);` 然后 `connectMode=CONNECTED`、`AllocPacket(byteSize,data)`（bitSize=byteSize*8）、
  `outBitStream`: `ID_NEW_INCOMING_CONNECTION + Write(systemAddress) + 10×Write(ipList[i]) + Write(sendPongTime) + Write(RakNet::GetTime())`，`SendImmediate(IMMEDIATE_PRIORITY, RELIABLE_ORDERED)`；`!alreadyConnected` → `PingInternal(systemAddress, true, UNRELIABLE)`（`ID_CONNECTED_PING + GetTime()`）。
- `OnConnectedPong`（:4008-4032）：`time=RakNet::GetTime()`；`ping = time>sendPingTime ? time-sendPingTime : 0`；
  `pingTime=(unsigned short)ping`；`clockDifferential = sendPongTime-(time/2+sendPingTime/2)`；
  `if (lowestPing==(unsigned short)-1 || lowestPing > (int)ping) lowestPing=(unsigned short)ping`；`++writeIndex==5 → 0`。
- `PING_TIMES_ARRAY_SIZE = 5`（RakNetTypes.h:437）；`PingAndClockDifferential { unsigned short pingTime; RakNet::Time clockDifferential; }`（RakPeer.h:606-610）。
- 初始化（AssignSystemAddressToRemoteSystemList :3407-3415）：`pingTime=65535`、`clockDifferential=0`、`writeIndex=0`、`lowestPing=65535`。

## 4. 映射设计

- `crates/mc-net/src/raknet/connection_accepted.rs`（新）：
  - 常量 `MAXIMUM_NUMBER_OF_INTERNAL_IDS=10`、`PING_TIMES_ARRAY_SIZE=5`；
  - `PingAndClockDifferential { ping_time: u16, clock_differential: u64 }`；
  - `PingTracker { entries[5], write_index, lowest_ping }`（Default 初始 65535/0/0/65535）+ `on_connected_pong(send_ping_time, send_pong_time, now)`；
  - `ConnectionAcceptedResult { allowed, already_connected, new_connect_mode, external_id, system_index, their_internal_system_address, send_ping_time, send_pong_time, producer_packet, new_incoming_connection, ping_packet }`；
  - `handle_connection_request_accepted(data, connect_mode, allow_connection_response_ip_migration, system_address, ip_list, now, ping_tracker) -> Option<ConnectionAcceptedResult>`。
- golden：`golden_gen.cpp` 新增 `make_connection_accepted_cases()`（复刻；`mhsk_read/write_sysaddr`、`RakNet::BitStream`），
  操作程序 `cfg/ipl/acc/pt`；`net/connection_accepted_cases.json`（7 组程序）；manifest files 202 → **203**。
- 差异：
  - `PingInternal`/`SendImmediate` 的发送队列/socket 未建模（返回报文）；
  - `firstExternalID`/remoteSystem 其他字段未建模（仅通过结果字段返回）；
  - 多个 `RakNet::GetTime()` 调用统一使用传入的 `now`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] REQUESTED_CONNECTION / HANDLING_CONNECTION_REQUEST 允许路径：解析字段、ping tracker 更新、NEW_INCOMING_CONNECTION（94 字节）与 PING（9 字节）
- [x] HANDLING_CONNECTION_REQUEST → already_connected=true 且不构造 PING 包
- [x] CONNECTED 无 migration → allowed=false（无包）；migration=true → 允许
- [x] 长度 ≤25 → None
- [x] ipList 自定义条目写入
- [x] ping 计算边界（`now <= sendPingTime` → 0；clock 差分与 writeIndex 回绕）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2z：CONNECTION_REQUEST_ACCEPTED 分支 |
| golden | 新增 `net/connection_accepted_cases.json`（7 组程序）→ files=203；`golden_connection_accepted` 1/1；共 **34** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **151/151**（新增 connection_accepted 3） |
| 关键发现（golden 锁定） | NEW_INCOMING_CONNECTION 固定 94 字节（1+7+10×7+8+8）；PING 9 字节（id0+now）；OnConnectedPong 的 ping/clock/lowestPing/writeIndex 更新；长度阈值严格 `>25`；`already_connected` 仅由 mode==5 决定 |
| confirm | `python tools/golden/verify.py` files=203 |
| 后续 | PORT-NET-038：阶段 3 开始 —— `RakPeer` 主循环/`RunUpdateCycle` 或 UDP socket 接线 |
