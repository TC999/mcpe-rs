---
id: PORT-NET-004
title: "包 codec 第三批（移动/实体生成/装备，M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/packet.rs
  - crates/mc-net/tests/golden_packet_c.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/packet_c_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-003]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

第三批包 codec：移动（MoveEntity / MoveEntity_PosRot / MovePlayer）、实体生成
（AddEntity / AddItemEntity / AddPainting / RemovePlayer）、装备
（PlayerEquipment / PlayerArmorEquipment / UpdateArmor）共 10 个包的 `write`/`read`。
AddMob/AddPlayer 依赖 `SynchedEntityData`，留到下一张卡（先移植 SynchedEntityData）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| MoveEntity 基类 | - | 默认包 | 只写 id 字节（129+15）；read 空 | L0 |
| MoveEntity_PosRot | - | entityId,x,y,z,yRot,xRot | id（129+18）+ i32 + 4×f32，**yRot 在 xRot 前** | L0 |
| MovePlayer | - | entityId,x,y,z,xRot,yRot | id（129+19）+ i32 + 4×f32，写出顺序 **yRot,xRot** | L0 |
| AddEntity（data>0） | - | type=300 | 线上 `(unsigned char)type=44`；i32;uchar;3×f32;int _data;3×short 速度（clamp±3.9×8000） | L0 |
| AddEntity（data=0） | - | - | 不写速度；读后 xd/yd/zd 默认 0 | L0 |
| AddItemEntity | - | id/itemId/itemCount/aux/x,y,z/_xa.. | i32;short;uchar;short;3×f32;3×signed char | L0 |
| AddPainting | - | motive | i32×5 + RakString motive | L0 |
| RemovePlayer | - | owner | i32 + RakNetGUID.g（u64 大端 8 字节） | L0 |
| PlayerEquipment | - | itemId/itemAuxValue | i32 + unsigned short ×2 | L0 |
| PlayerArmorEquipment | - | 4 槽 | i32 + 4×signed char | L0 |
| UpdateArmor | - | - | 空包体，只有 id（129+35） | L0 |

## 3. 源行为笔记

- `MoveEntityPacket`（MoveEntityPacket.h:13-18）：基类 `write` 只写 id，
  `read` 空；`MoveEntityPacket_PosRot`（:53-73）写 entityId,x,y,z,**yRot,xRot**。
- `MovePlayerPacket`（MovePlayerPacket.h:26-50）：同样 **先 yRot 后 xRot**。
- `AddEntityPacket`（AddEntityPacket.h:29-79）：`bType=(unsigned char)type`；
  `hasMovementData()` = `_data > 0`；速度编码 `(short)(8000*clamp(v,-3.9,3.9))`，
  读回 `short/8000.0f`。
- `AddItemEntityPacket`（AddItemEntityPacket.h:44-66）：字段序 id(int), itemId(short),
  itemCount(uchar), auxValue(short), x,y,z(float), _xa,_ya,_za(signed char)；
  访问器 `xa() = _xa / 128.0f`。
- `AddPaintingPacket`（AddPaintingPacket.h:20-38）：`dir` 默认 -1；`motive` 走
  `Write(RakString)` / `Read(RakString)`。
- `RemovePlayerPacket`（RemovePlayerPacket.h:19-31）：`owner` 是 `RakNetGUID`；
  `BitStream::Write(const RakNetGUID&)` → `Write(g)`（`uint64_t`，大端）。
- `PlayerEquipmentPacket`：`unsigned short itemId/itemAuxValue`。
- `PlayerArmorEquipmentPacket`：`signed char head/torso/legs/feet`。
- `UpdateArmorPacket`（UpdateArmorPacket.h:16-26）：空包体。
- 源默认构造多数字段未初始化 → Rust 默认 0（差异同前）。

## 4. 映射设计

- `mc-net::packet` 追加：`MoveEntityPacket`（默认 has_rot=false）、`MoveEntityPacketPosRot`
  （默认 has_rot=true）、`MovePlayerPacket`、`AddEntityPacket`（`data` 字段 + `has_movement_data()`）、
  `AddItemEntityPacket`（`xa()/ya()/za()` 访问器）、`AddPaintingPacket`（默认 dir=-1）、
  `RemovePlayerPacket`（`owner: u64`）、`PlayerEquipmentPacket`、
  `PlayerArmorEquipmentPacket`、`UpdateArmorPacket`。
- golden：`golden_gen.cpp` 新增 `make_packet_c_cases()`，`tests/golden/net/packet_c_cases.json`
  （write 12 / read 12）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 10 个包 write/read L0 对拍（含 yRot/xRot 顺序、type 截断、AddEntity 两种 data 分支）
- [x] RemovePlayer owner u64 大端
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 默认构造未初始化字段 | C++ 未初始化 | Rust 默认值 | 安全确定 |
| AddPlayer/AddMob | 依赖 SynchedEntityData | 留到下一张卡 | 分包控制范围 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_packet_c` **1/1 通过**（write 12 / read 12） |
| 回归 | lib 10/10 + golden 4 个测试全绿 |
| 生成器 | 重建 + 重跑仅新增 `net/packet_c_cases.json` + manifest（files 172 → 173） |
| 后续 | PORT-NET-005 SynchedEntityData + AddMob/AddPlayer/SetEntityData；之后容器/区块/启动/使用物品 |
