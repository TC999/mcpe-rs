---
id: PORT-NET-005
title: "SynchedEntityData + AddMob/AddPlayer/SetEntityData（M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-core/src/data_io.rs
  - crates/mc-core/src/lib.rs
  - crates/mc-world/src/pos.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/src/entity/synched.rs
  - crates/mc-world/src/entity/mod.rs
  - crates/mc-net/src/packet.rs
  - crates/mc-net/tests/golden_packet_d.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/packet_d_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-004, PORT-WORLD-043]
equivalence: L0
estimate: 2d
---

## 1. 目标

移植 `SynchedEntityData`（实体同步数据打包/解包 + `DataIO` 原语接口 + `Pos`），
并补齐依赖它的 `AddMobPacket` / `AddPlayerPacket` / `SetEntityDataPacket` 三个包。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| `DataIO` 原语 | - | byte/short/int/float/double/long long | 本机字节序的原始字节（源 `writeBytes(&v, sizeof)`） | L0 |
| `writeString` | - | 字符串 | `int len = n & 0x7fff` 的 short（小端）+ 原始字节 | L0 |
| `readString` | - | 字节 | `len > 32766` 钳到 32766；遇首个 NUL 截断；负长度（源 UB）→空串 | L0 |
| 数据项头 | - | type + id | `header = ((type << 5) | (id & 0x1f)) & 0xff`（1 字节） | L0 |
| 7 种值编码 | - | byte/short/int/float/string/iteminstance/pos | 见 §3；iteminstance 写 `short Item::id`、`byte count`、`short aux` | L0 |
| `packAll` | 已 define | 全部项 | 按 id 升序写项 + `EOF_MARKER=0x7f` | L0 |
| `pack`（静态） | 项列表 | - | 顺序写给定项 + EOF | L0 |
| `unpack` | 字节流 | 项序列 | 读到 EOF 返回 `Vec<DataItem>`（每项 dirty=true） | L0 |
| `packDirty` | 整体脏 | - | 仅当整体脏时取脏项并清项脏；恒清整体脏 | L1 |
| `define/get/set` | - | id 越界/重复/类型不符 | 忽略（源日志 + return）；get 类型不符返回 0/空 | L1 |
| AddMobPacket | - | 实体数据 | id 129+7；i32 entityId/type；3×f32；yRot/xRot char；`packAll` | L0 |
| AddMob 读旋转 | - | ry/rx | **源 bug 锁定**：`yRot = Rot_degreesToChar(ry)`、`xRot = Rot_charToDegrees(rx)` | L0 |
| AddPlayerPacket | - | owner/name/... | id 129+8；u64 owner；RakString name；i32；3×f32；2×char；2×i16；`packAll` | L0 |
| SetEntityDataPacket | - | id + 项列表 | id 129+37；i32 id；`SynchedEntityData::pack` | L0 |

## 3. 源行为笔记

- `DataIO.h:58-75/87-116`：原语直接 `writeBytes(&v, sizeof)`/`readBytes(&o, sizeof)` → 本机字节序。
- `DataIO.cpp:7-13` `writeString`：`int length = v.length() & 0x7fff; writeShort(length);
  writeBytes(v.c_str(), length)`；`:18-29` `readString`：`len > MAX_STRING_LENGTH-1(32766)` 钳制、
  `std::string(buffer)` 遇 NUL 截断。
- `SynchedEntityData.h:123-134`：type 0..6，`TYPE_MASK=0xe0`、`TYPE_SHIFT=5`、
  `MAX_ID_VALUE=0x1f`；`EOF_MARKER=0x7f`（:110）。
- `SynchedEntityData.cpp`：
  - `writeDataItem`（:132-173）：header 1 字节 + 值；iteminstance 写 `instance.getItem()->id`
    （`Item::id`，完整 id）为 short、count 为 byte、aux 为 short；
  - `pack`（:17-25）写给定列表 + EOF；`packAll`（:44-51）按 map（id 升序）写全部 + EOF；
  - `packDirty`（:27-42）：仅 `_isDirty` 为真时遍历并取脏项；`define` 只置项的 dirty=true，
    **不置整体 _isDirty**；
  - `unpack`（:53-104）：读 header，`type=(h&0xe0)>>5`，`id=h&0x1f`，逐类型读值；
    未知 type 时源压入 NULL（后续解引用崩溃）；
  - `assignValues`（:106-130）：按 id 找到既有项，再经类型匹配的 `set`。
- `AddMobPacket.h:37-62`：写 entityId(int), type(int), x/y/z(float),
  `Rot_degreesToChar(yRot)`, `Rot_degreesToChar(xRot)`, 然后 `_entityData->packAll`；
  读顺序相同（先 ry 后 rx），然后 `SynchedEntityData::unpack`；
  **第 59 行 `yRot = Rot_degreesToChar(ry)`（原文如此，非反算）**，xRot 才是 `Rot_charToDegrees(rx)`。
- `AddPlayerPacket.h:56-97`：写 id, owner(RakNetGUID.g u64 大端), name(RakString),
  entityId, x/y/z, yRot/xRot char, carriedItemId(short), carriedItemAuxValue(short), packAll；
  读同上，第 72 行同样的 `yRot = Rot_degreesToChar(ry)`。
- `SetEntityDataPacket.h:33-47`：写 id(int) + `SynchedEntityData::pack(&packedItems, &dos)`；
  读 id + `unpack`。
- `RakDataIO.h:10-47`：`RakDataOutput::writeBytes = bitStream.WriteBits(data, bytes*8)`；
  `RakDataInput::readBytes = bitStream.ReadBits(data, bytes*8)`（忽略返回值）。
- `Pos.h`：`x + (z << 8) + (y << 16)` 哈希、方向/偏移方法。

## 4. 映射设计

- `mc-core::data_io`（新增）：`DataOutput`/`DataInput` trait + 原语默认方法 +
  `MAX_STRING_LENGTH`。
- `mc-world::pos`（新增）：`Pos`（x,y,z i32；hash/compare/offset/方向方法/to_string）。
- `mc-world::entity::synched`（新增）：`DataValue`（7 型）、`DataItem`、
  `SynchedEntityData`（`BTreeMap<i32, DataItem>` 按 id 升序）：`define/get_*/set/mark_dirty/
  is_dirty/pack/pack_all/pack_dirty/unpack/assign_values/write_data_item`。
- `mc-net::packet` 追加：私有 `BitDataOutput`/`BitDataInput`（实现 Data trait，桥接 BitStream
  的 `write_bytes_bits`/`read_bits`）；`AddMobPacket`、`AddPlayerPacket`、
  `SetEntityDataPacket`；旋转按源 Bug 复刻（yRot 用 `rot_degrees_to_char`）。
- golden：`golden_gen.cpp` 新增 `make_packet_d_cases()`（复刻 writeDataItem/pack/unpack +
  DataIO 原语 + 三包），`tests/golden/net/packet_d_cases.json`（9 用例）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] DataIO 原语与字符串小端长度/截断语义
- [x] SynchedEntityData 7 类值 packAll/unpack/pack，header/EOF 字节级
- [x] AddMob/AddPlayer/SetEntityData write/read L0 对拍
- [x] 源 `yRot = Rot_degreesToChar(ry)` Bug 原样锁定
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `set` 不存在的 id | `itemsById[id]` 插入空指针项，后续 packAll 解引用崩溃 | 忽略不插入 | 源为 UB/崩溃路径；正常用法等价 |
| `unpack` 未知 type | 压入 NULL 项 | 停止解析 | 源后续解引用崩溃 |
| `AddMob/AddPlayer` 默认构造写 | `_entityData` 为 NULL → 崩溃 | 写空数据（仅 EOF） | 安全等价 |
| `RakDataInput::readBytes` 越界 | 目标内存未初始化（UB） | 清零 | 安全确定 |
| 负字符串长度 | `new char[负]`（UB） | 空串 | 安全 |
| `setFlag/clearFlag/getFlag` | 模板字节位操作 | 本卡未移植（后续实体卡） | 范围控制 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_packet_d` **1/1 通过**（9 用例：synched pack/unpack/subset + addmob/addplayer/setentitydata） |
| 单元 | `mc-core --lib` 45/45（含 data_io 3）；`mc-world --lib` 82/82（含 synched 6、pos 3） |
| 关键发现 | `define` 只置项脏不置整体脏；`packDirty` 在整体不脏时返回空且**不清**项脏 |
| 关键发现 | AddMob/AddPlayer 读侧 `yRot = Rot_degreesToChar(ry)`（源 bug 原文）；90° 写 → 读回 45.0 |
| 生成器 | 重建 + 重跑仅新增 `net/packet_d_cases.json` + manifest（files 173 → 174） |
| 后续 | PORT-NET-006 剩余包（容器 6 包、ChunkData、StartGame、PlaceBlock、UseItem、SendInventory、TeleportEntity）→ createPacket 注册表 → 网络处理器 → RakNetInstance |
