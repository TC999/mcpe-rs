---
id: PORT-NET-006
title: "包 codec 第四批（容器/区块/启动/放置/使用物品/库存/传送，M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/bitstream.rs
  - crates/mc-net/src/packet.rs
  - crates/mc-net/tests/golden_packet_e.rs
  - crates/mc-world/src/level.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/packet_e_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-005, PORT-WORLD-043]
equivalence: L0
estimate: 2d
---

## 1. 目标

收尾 packet codec：容器 6 包、`ChunkDataPacket`（含 `updateMap` 区块增量序列化）、
`StartGamePacket`、`PlaceBlockPacket`、`UseItemPacket`、`SendInventoryPacket`、
`TeleportEntityPacket`；并补 `BitStream` 的位流拷贝与 `LevelChunk::updateMap` 跟踪。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| ContainerOpen | - | cid/type/size/title | u8×3 + RakString title | L0 |
| ContainerClose | - | cid | u8 | L0 |
| ContainerSetData | - | cid/id/value | u8 + i16 + i16 | L0 |
| ContainerSetSlot | - | cid/slot/item | u8 + i16 + PacketUtil item；`setType` 不上线 | L0 |
| ContainerSetContent | - | cid/items | u8 + i16 count + 每项 PacketUtil item | L0 |
| ContainerAck | - | cid/uid/accepted | u8 + i16 + **1 bit bool**（总 33 bit 样本） | L0 |
| ChunkData 构造 | 区块样本 + updateMap | - | 每列 1 字节位图；置位段写 16 字节 blocks + 8 字节 data | L0 |
| ChunkData 包 | - | x/z/chunkData | id + i32 + i32 + `Write(chunkData)`（复制全部未读位） | L0 |
| StartGame | - | seed/ver/gameType/entityId/xyz | `long` 4 字节 + int×3 + f32×3 | L0 |
| PlaceBlock | - | - | i32 entityId, i32 x, i32 z, u8 y/facing/blockId/blockData | L0 |
| UseItem | - | - | i32×4 + i16 itemId + u8 itemData + i32 entityId + f32×3 click；`item` 不上线 | L0 |
| SendInventory | - | entityId/extra/numItems/items | i32 + u8 + i16 + numItems 项 + 4 护甲项 | L0 |
| TeleportEntity | - | - | i32 + f32×3 + yRot/xRot char + cause；读侧 yRot 走 `Rot_degreesToChar`（源 bug） | L0 |
| BitStream 位流拷贝 | - | 两个 BitStream | `Write(BitStream&)` 复制未读位并推进源读游标；`Read(BitStream&)` 取剩余位 | L0 |
| updateMap 跟踪 | setTile / setTileAndData | y 段 | `update_map[x \| (z<<4)] \|= 1 << (y >> 4)` | L1 |

## 3. 源行为笔记

- `ContainerAckPacket`：`accepted` 是 `bool` → `BitStream::Write(bool)` **1 bit**（BitStream.h:1116-1122）。
- `ContainerSetSlotPacket`：`setType` 只在构造器赋值，不参与 write/read。
- `ContainerSetContentPacket`：count 为 `(short)items.size()`；read 循环 `numItems` 次。
- `UseItemPacket`：write 顺序 x,y,z,face,itemId,itemData,entityId,clickX,clickY,clickZ；不含 item。
- `SendInventoryPacket`：`ExtraDrop=1`、`NumArmorItems=4`；write 前 numItems 项 + 后 4 项；
  read 读 `numItems + 4` 项。
- `ChunkDataPacket`（ChunkDataPacket.h:37-85）：
  - 每列 `updateBits = chunk->updateMap[i]`；写 1 字节；`> 0` 时
    `colDataPosition = (i%16)<<11 | (i/16)<<7`，对 `set=0..8` 若 `(updateBits & (1<<set))` 非 0：
    写 `blocks[col + (set<<4)]` 起 16 字节，再写 `data[(col + (set<<4))>>1]` 起 8 字节；
  - 外层 `Write(chunkData)` → `Write(BitStream&)` 复制 `chunkData.NumberOfBitsUsed - ReadOffset` 位；
  - read：`Read(x); Read(z); Read(chunkData)` → `chunkData.Write(this)` 取剩余未读位。
- `StartGamePacket`：`long levelSeed` — MSVC/ARM32 4 字节（差异：iOS 64 位 long 为 8 字节）。
- `TeleportEntityPacket`：read 侧 `yRot = Rot_degreesToChar(ry)`（源 bug，同 AddMob）；
  `createPacket` 中该项被注释（Packet.cpp:62-64），类本体照实移植。
- `LevelChunk`（LevelChunk.cpp:55/100/140/329-331）：构造与 `clearUpdateMap` 清零 256 字节；
  setTile / setTileAndData 成功后 `updateMap[x | (z<<4)] |= 1 << (y >> 4)`（`UpdateMapBitShift=4`）。
- `BitStream::Write(BitStream*)`（BitStream.cpp:179-235）与 `Read(BitStream*)`（243-259）见上。

## 4. 映射设计

- `mc-net::bitstream` 追加：`reset`、`write_bitstream_bits`、`write_bitstream`、`read_bitstream`。
- `mc-net::packet` 追加：`ContainerOpen/Close/SetData/SetSlot/SetContent/Ack`、
  `ChunkDataPacket`（`from_chunk` + `encode_chunk_data`）、`StartGamePacket`、
  `PlaceBlockPacket`、`UseItemPacket`、`SendInventoryPacket`、`TeleportEntityPacket`；
  `container_set_type::*` 常量。
- `mc-world::level::LoadedChunk` 追加 `update_map: [u8; 256]`、`clear_update_map`、`mark_update`；
  `set_tile_no_update` / `set_tile_and_data` 成功后标记。
- golden：`make_packet_e_cases()`（12 写 + 12 读），`tests/golden/net/packet_e_cases.json`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 12 个包 write/read L0 对拍（含 ContainerAck 的 1-bit bool、ChunkData 2888 bit 样本）
- [x] BitStream 位流拷贝与 reset 单测
- [x] updateMap 跟踪（setTile / setTileAndData）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| SendInventory 越界项 | `items[i]` UB | 缺失写空实例 | 安全 |
| ContainerSetContent/SendInventory 读超量 | 源不校验，读到尽/越界 | 失败项以空实例填充 | 安全确定 |
| StartGame `long` | 平台相关（MSVC 4 / iOS 8） | `i32`（主平台 Windows/Android） | 主平台对齐 |
| TeleportEntity 注册 | createPacket 注释掉 | codec 完整移植，不进 createPacket（后续注册表卡按其源注释） | 等价 |
| 读取时旋转 Bug | yRot = Rot_degreesToChar(ry) | 原样锁定 | 行为等价优先 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_packet_e` **1/1 通过**（write 12 / read 12） |
| 单元 | `mc-net --lib` 12/12（bitstream 新增 reset/位流拷贝 2 项） |
| 回归 | `mc-world` 全量测试；6 个 golden 测试全绿 |
| 生成器 | 重建 + 重跑仅新增 `net/packet_e_cases.json` + manifest（files 174 → 175） |
| 剩余 | 源 `network/packet/` 50 个包头 / 51 个 packet 类（MoveEntity 有基类+PosRot）已全部移植；TeleportEntity 在源 createPacket 中被注释（后续注册表按其源注释处理）；下一步 PORT-NET-007 `MinecraftPackets::createPacket` 注册表 + 网络处理器 |
