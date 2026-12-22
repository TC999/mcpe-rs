---
id: PORT-NET-012
title: "RakNet 协议子集阶段 2a：CheckSum + 离线消息识别/握手（M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/src/raknet/checksum.rs
  - crates/mc-net/src/raknet/offline.rs
  - crates/mc-net/src/raknet_instance.rs
  - crates/mc-net/src/lib.rs
  - crates/mc-net/tests/golden_checksum.rs
  - crates/mc-net/tests/golden_offline.rs
  - cpp/tools/golden/golden_gen.cpp
  - cpp/tools/golden/CMakeLists.txt
  - tests/golden/net/checksum_cases.json
  - tests/golden/net/offline_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-011]
equivalence: L0
estimate: 2d
---

## 1. 目标

ADR-002 阶段 2 第一块：移植 `raknet/CheckSum.{h,cpp}` 与 `raknet/RakPeer.cpp`
`ProcessOfflineNetworkPacket`（:4149-4296）中的离线消息纯逻辑：
离线消息识别（`is_offline_message`）、`ID_UNCONNECTED_PING` → `ID_UNCONNECTED_PONG` 回应、
`ID_UNCONNECTED_PONG` 交付包构造；补齐协议所需的 `ID_*` 常量；全部 L0 golden 对拍。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| CheckSum 初值 | 新建 | - | `sum=0, r=55665, c1=52845, c2=22719` → `get()==0` | L0 |
| `add_u8` | - | 1 字节 | `cipher=(value ^ (r>>8)) as u8`；`r=((cipher as u16)+r)*c1+c2 (u16)`；`sum+=cipher` | L0 |
| `add_u16/u32` | - | 数值 | 按**本机字节序**逐字节 `add_u8` | L0 |
| `add_bytes` | - | 字节串 | 顺序逐字节 `add_u8` | L0 |
| `clear` | 已累加 | - | 恢复初值 | L0 |
| `is_offline_message` | - | 长度 ≤2 | true | L0 |
| `is_offline_message` | - | PING/PING_OPEN_CONNECTIONS（长度 1+Time+16 且偏移 1+Time 处为 OFFLINE_ID） | true；否则按后续分支 | L0 |
| `is_offline_message` | - | PONG（长度下限 1+TimeMS+8+16，偏移 1+Time+8 处为 OFFLINE_ID） | 见源；29..32 长度区间源 UB，Rust false（差异） | L0 |
| `is_offline_message` | - | OUT_OF_BAND_INTERNAL / OPEN_CONNECTION_* / ATTEMPT_FAILED / NO_FREE / BANNED / ALREADY_CONNECTED / IP_RECENTLY / INCOMPATIBLE_PROTOCOL | 各按源长度与偏移比较 | L0 |
| `unconnected_ping_response` | - | id 1/2 + Time(u64) + OFFLINE_ID（长度 25） | id 1 恒响应；id 2 仅 allow；产出 `ID_UNCONNECTED_PONG + sendPingTime(u64) + myGuid(u64) + OFFLINE_ID + offlinePingResponse` 与 `delivered_id` | L0 |
| `unconnected_pong_delivery` | - | 合法 PONG（长度 [29,433) 且 ≥33） | `guid=Read(u64@9)`；产出 `ID_UNCONNECTED_PONG + pingMS(u32) + 尾部数据` | L0 |

## 3. 源行为笔记

- `CheckSum.h:13-45`：`Clear(): sum=0; r=55665; c1=52845; c2=22719;`
  `CheckSum.cpp:55-60` `Add(unsigned char value)`：`cipher=(value ^ (r>>8)); r=(cipher+r)*c1+c2; sum+=cipher;`
  （`cipher` 为 unsigned char；r 为 unsigned short 写回截断；sum 为 unsigned int 回绕）。
  `CheckSum.cpp:15-47` `Add(unsigned int/unsigned short)` 用 union 逐字节（本机字节序）。
  `CheckSum.cpp:68-73` `Add(unsigned char*, unsigned int)` 逐字节。
- `RakPeer.cpp:127`：`OFFLINE_MESSAGE_DATA_ID[16]={00,FF,FF,00,FE,FE,FE,FE,FD,FD,FD,FD,12,34,56,78}`；
  `:119` `MAX_OFFLINE_DATA_LENGTH=400`。
- `RakNetDefines.h:12-13` 默认 `__GET_TIME_64BIT 1` → `RakNet::Time = u64`、`TimeMS = u32`、
  `TimeUS = u64`（RakNetTime.h:11-18）；`RakNetGUID::size() = 8`（RakNetTypes.h）。
- `RakPeer.cpp:4181-4225` 离线判定分支（长度与 memcmp 偏移）：
  `len<=2 → true`；
  `(id==1||id==2) && len==1+sizeof(Time)+16 → memcmp(data+1+sizeof(Time), 16)`；
  `id==28 && len>=1+sizeof(TimeMS)+8+16 → memcmp(data+1+sizeof(Time)+8, 16)`；
  `id==13 && len>=1+8+16 → memcmp(data+1+8, 16)`；
  `id∈{6,8,5,7,17,20,23,18,26} && len>=1+8+16 → memcmp(data+1, 16)`；
  `id==25 && len==2+8+16 → memcmp(data+2, 16)`。
- `RakPeer.cpp:4233-4270`：`id∈{1,2} && length==1+Time+16`；`id==1 || AllowIncomingConnections()`；
  `IgnoreBits(8); Read(sendPingTime);` 输出：`(MessageID)ID_UNCONNECTED_PONG` + `sendPingTime` +
  `myGuid`（写 `g`，u64）+ `WriteAlignedBytes(OFFLINE_MESSAGE_DATA_ID,16)` +
  `Write(offlinePingResponse)`；并上送 1 字节包 `data[0]=data[0]`。
- `RakPeer.cpp:4273-4295`：`id==28 && len>=1+TimeMS+8+16 && len<1+Time+8+16+400`；
  `Read(ping: Time u64); Read(packet->guid);` 输出 `ID_UNCONNECTED_PONG + (TimeMS)ping + tail`
  （tail = data+1+Time+8+16 起）。
- `RakNetInstance.cpp:12-13` `APP_IDENTIFIER="MCCPP;Demo;"`、`APP_IDENTIFIER_MINECON="MCCPP;MINECON;"`；
  `announceServer` 的 offline response 字节 = `BitStream::Write(RakString)`（len u16 BE + 原始字节），
  golden `ping_pong` 的 response 输入即该编码。

## 4. 映射设计

- `crates/mc-net/src/raknet/{mod.rs,checksum.rs,offline.rs}`（新模块 `mc_net::raknet`）：
  - `checksum::CheckSum`：`new/clear/add_u8/add_u16/add_u32/add_bytes/get`；
  - `offline`：`OFFLINE_MESSAGE_DATA_ID`、`MAX_OFFLINE_DATA_LENGTH`、`SIZE_OF_TIME/ TIME_MS/
    RAKNET_GUID_SIZE`、`is_offline_message`、`PingResponse{ pong, delivered_id }`、
    `unconnected_ping_response`、`PongDelivery{ guid, data }`、`unconnected_pong_delivery`。
- `raknet_instance::message_id` 增添：`ID_OUT_OF_BAND_INTERNAL=13`、`ID_ALREADY_CONNECTED=18`、
  `ID_NO_FREE_INCOMING_CONNECTIONS=20`、`ID_CONNECTION_BANNED=23`、
  `ID_INCOMPATIBLE_PROTOCOL_VERSION=25`、`ID_IP_RECENTLY_CONNECTED=26`、`ID_TIMESTAMP=27`、
  `ID_ADVERTISE_SYSTEM=29`（由源枚举顺序核对）。
- golden：
  - `golden_gen.cpp` 新增 `make_checksum_cases()`（链接真实 `raknet/CheckSum.cpp`，程序化操作串）、
    `make_offline_cases()`（复刻离线子集，用真实 `BitStream` 产生字节）；
  - `tests/golden/net/checksum_cases.json`（10 例）、`net/offline_cases.json`（13 detect + 3 ping_pong +
    2 pong_deliver）；`CMakeLists.txt` 加 `raknet/CheckSum.cpp`。
- 差异：
  - 源 `is_offline_message` 对 PONG 在长度 29..32 时读逻辑长度之外（UB）→ Rust 返回 false；
  - 源 `unconnected_pong_delivery` 在长度 29..32 时 `WriteAlignedBytes` 长度下溢（UB）→ Rust 返回 None；
  - 源 `ProcessOfflineNetworkPacket` 的插件回调、封禁检查、`AddPacketToProducer` 的 guid/systemIndex
    语义、ASSERT 等不在本卡（留给真实 `RakPeer` 实现阶段 2b）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] CheckSum L0 golden（10 例：单字节/多字节/clear/u16/u32/字节串）
- [x] 离线消息识别 13 例（各 id 分支 + 长度/前缀破坏）
- [x] `ID_UNCONNECTED_PING` 回应（ping 恒响应、OPEN_CONNECTIONS 受 allow 控制）3 例
- [x] `ID_UNCONNECTED_PONG` 交付 2 例（Time→TimeMS 截断）
- [x] 协议常量补齐（message_id）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_checksum` 1/1、`golden_offline` 3/3；共 **9** 个 golden 测试全绿 |
| 单元 | `mc-net --lib` **52/52**（新增 raknet::checksum 2 + raknet::offline 5） |
| confirm | `python tools/golden/verify.py` files=178（新增 checksum_cases.json、offline_cases.json） |
| 生成器 | 重建 `golden-gen`（链接真实 `CheckSum.cpp`）并重跑，仅新增两个 net golden 文件 |
| 后续 | PORT-NET-013 阶段 2b：连接管理（ID_CONNECTION_REQUEST/ACCEPTED/NEW_INCOMING_CONNECTION 等）+ offline 握手请求/应答编解码 + 真实 `RakPeer` 雏形 |
