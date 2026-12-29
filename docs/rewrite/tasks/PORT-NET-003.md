---
id: PORT-NET-003
title: "包 codec 第二批（实体/事件/爆炸/设置/告示牌，M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/packet.rs
  - crates/mc-net/tests/golden_packet_b.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/packet_b_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-002]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

第二批包 codec：速度/实体/事件/爆炸/冒险设置/告示牌等 13 个包的 `write`/`read` 移植与对拍，
含 `DataIO` 字符串的小端长度编码（告示牌四行）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 包 id | - | 常量 | SETENTITYMOTION=38, REMOVEENTITY=12, TAKEITEMENTITY=14, HURTARMOR=36, SETHEALTH=39, SETSPAWN=40, RESPAWN=42, LEVELEVENT=25, TILEEVENT=26, ENTITYEVENT=27, EXPLODE=24, ADVENTURESETTINGS=53, SIGNUPDATE=52；首字节 = 129+id | L0 |
| SetEntityMotion | - | xd/yd/zd | 写：`(short)(8000*clamp(v,-3.9,3.9))`；读：`v = short/8000.0f` | L0 |
| RemoveEntity | - | entityId | int | L0 |
| TakeItemEntity | - | itemId,playerId | int,int | L0 |
| HurtArmor | - | dmg | **signed char** 1 字节 | L0 |
| SetHealth | - | health | 写 `(signed char)health`；读 `health=tmpHealth` | L0 |
| SetSpawnPosition | - | x,z,y | int,int,**uchar**；`entityId` 不序列化 | L0 |
| Respawn | - | entityId,x,y,z | int + 3×f32 大端位模式 | L0 |
| LevelEvent | - | eventId,x,y,z,data | **short**×4 + int | L0 |
| TileEvent | - | x,y,z,b0,b1 | int×5 | L0 |
| EntityEvent | - | entityId,eventId | int + **uchar** | L0 |
| Explode | - | 圆心/半径 + TilePos 列表 | 4×f32 + int count + 每项 3×**i8** 相对整格偏移；读还原绝对坐标 | L0 |
| AdventureSettings | - | flags | **u32** 大端 | L0 |
| SignUpdate | - | x,y,z,4 行 | short/uchar/short + 每行 `DataIO::writeString`（**小端 u16 长度** + 原始字节）；读后每行截 15 字节 | L0 |

## 3. 源行为笔记

- `SetEntityMotionPacket.h:30-45`：`M=3.9f`；`short xa = (short)(8000.0f * Mth::clamp(xd,-M,M))`；
  read：`xd = xa / 8000.0f`（先 short 再转 float）。
- `SetHealthPacket.h:23-34`：写 `(signed char)health`；读 `signed char tmp` 再赋值（负值经符号扩展）。
  `HEALTH_MODIFY_OFFSET = -64`。
- `SetSpawnPositionPacket.h:27-41`：只写 `x,z,y`；`entityId` 字段存在但**不在线上**。
- `LevelEventPacket.h:26-43`：`short eventId, x, y, z; int data`。
- `ExplodePacket.h:24-76`：写 `(int)x`（截断）为基准；`(signed char)(tp.x - xp)`；
  读 `toBlow.reserve(count)` + `TilePos(xp+xx, yp+yy, zp+zz)`。
- `SignUpdatePacket.h:28-54`：坐标 `short xx=x; uchar yy=y; short zz=z` 截断；
  `RakDataOutput::writeString` → `DataIO.cpp:7-13`：`int length = len & 0x7fff; writeShort(length);
  writeBytes(v.c_str(), length)`，`RakDataIO.h:17-19` 的 `writeBytes` 是
  `WriteBits(data, bytes*8)`（**原样字节**），而 `writeShort` 直接写 `&v, 2`（本机小端）→
  线上是**小端 u16 长度** + 原始字节（与 RakString 的大端长度不同）。
  `readString`（DataIO.cpp:18-29）：`len = readShort(); if (len > 32766) len = 32766;` 读 len 字节，
  C 字符串构造（遇到首个 NUL 截断）；SignUpdate 再 `resize(MAX_LINE_LENGTH=15)`。
  注：`readString` 对负长度未检查（UB）→ Rust 按空串处理。
- `RemoveEntityPacket`/`TakeItemEntityPacket`/`TileEventPacket`/`EntityEventPacket`/
  `AdventureSettingsPacket`：逐字段顺序同头文件。

## 4. 映射设计

- `mc-net::packet` 追加：`TilePos`、`SetEntityMotionPacket`、`RemoveEntityPacket`、
  `TakeItemEntityPacket`、`HurtArmorPacket`、`SetHealthPacket`、`SetSpawnPositionPacket`、
  `RespawnPacket`、`LevelEventPacket`、`TileEventPacket`、`EntityEventPacket`、
  `ExplodePacket`、`AdventureSettingsPacket` + `adventure_flags::*`、`SignUpdatePacket`；
  私有 `write_data_string`/`read_data_string` 复刻 DataIO 小端字符串。
- 读失败保留默认值（同 NET-002 约定）。
- golden：`golden_gen.cpp` 新增 `make_packet_b_cases()`（复刻 write/read + 真实 BitStream），
  `tests/golden/net/packet_b_cases.json`（write 13 / read 13）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 13 个包 write 字节/位数 L0 对拍
- [x] 13 个包 read 字段对拍（含浮点位模式）
- [x] SetEntityMotion 钳制/还原、SetHealth/HurtArmor signed char、Explode 相对偏移、SignUpdate 小端长度与 15 字节截断
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| Explode 负 count | `reserve(负)` 巨量分配（UB） | 当空表 | 安全 |
| DataIO 负长度 | `new char[负]`（UB） | 空串 | 安全 |
| 未初始化字段 | C++ 默认构造未初始化 | Rust 默认值 | 安全确定 |
| 超长字符串边界 | 源任意 l | Rust 按 l 分配、截断同源 | 安全 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_packet_b` **1/1 通过**（write 13 / read 13） |
| 回归 | `golden_bitstream` 1/1、`golden_packet` 1/1、lib 10/10 |
| 生成器 | 重建 + 重跑仅新增 `net/packet_b_cases.json` + manifest（files 171 → 172） |
| 后续 | PORT-NET-004 第三批包（移动/实体生成/装备/容器/区块） |
