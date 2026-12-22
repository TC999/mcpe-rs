---
id: PORT-NET-009
title: "ClientSideNetworkHandler 区块请求状态机与 ChunkData/UpdateBlock 应用（M5 部分移植）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/src/lib.rs
  - crates/mc-world/src/tile_table.rs
  - tools/golden/extract_tiles.py
depends_on: [PORT-NET-008]
equivalence: L1
estimate: 2d
---

## 1. 目标

移植 `ClientSideNetworkHandler` 中不依赖 `Minecraft`/`MultiPlayerLevel`/实体系统的部分：
区块请求队列（`clearChunksLoaded` / `arrangeRequestChunkOrder` / `requestNextChunk` /
`isChunkLoaded` / `areAllChunksLoaded`）、`onConnect`、`levelGenerated`、
`handle(UpdateBlockPacket*)`、`handle(ChunkDataPacket*)`；并补 `Tile::transformToValidBlockId`。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| `clearChunksLoaded` | - | - | 256 项 `{i/16, i%16}`；`chunksLoaded` 全 false | L1 |
| `isChunkLoaded` | 任意 | 越界 x/z | 返回 **true**（源 LOGE 后 true） | L1 |
| `isChunkLoaded` | 已标记 | (x,z) | `chunksLoaded[x*16+z]` | L1 |
| `areAllChunksLoaded` | - | - | `requestNextChunkPosition >= 256` | L1 |
| `requestNextChunk` | index<256 | sink | 发 `RequestChunkPacket(list[index])`，index/position 各 +1；index==256 时不再发 | L1 |
| `arrangeRequestChunkOrder` | - | 玩家位置 `Some((x,z))` / `None` | 先 clear；中心 = 玩家所在区块（`floor(x/16)`）或 (8,8)；按距离平方排序 | L1 |
| `onConnect` | - | hostGuid/name | `server_guid = hostGuid`；clear；发 `LoginPacket(name, 9, 9)` | L1 |
| `levelGenerated` | - | 玩家位置 | 发 `ReadyPacket(READY_CLIENTGENERATION)`；arrange；requestNextChunk | L1 |
| `handle(UpdateBlock)` | 区块已加载 | blockId 合法/非法 | `setTileAndData(x,y,z, transform(blockId,x,y,z), blockData)` | L1 |
| `handle(UpdateBlock)` | 区块未加载 | - | 压入 `bufferedBlockUpdates`（setData=true） | L1 |
| `handle(ChunkData)` | 新区块 | updateMap 位图 | 逐列读位图；置位段读 16B blocks + 8B data；方块写 `setTileNoUpdate`（经 transform）、元数据 memcpy；`chunk.unsaved=false` | L1 |
| `handle(ChunkData)` 全部加载 | - | 第 256 块 | 发 `ReadyPacket(READY_REQUESTEDCHUNKS)`，回放缓冲更新（setData→setTileAndData，否则 setTile）并清空 | L1 |
| `handle(ChunkData)` 未全加载 | - | - | 调 `requestNextChunk` | L1 |
| `transformToValidBlockId` | - | 合法 id / 非法 id / 0 | 合法原样；`blockId != 0` 且非法 → `(x+y+z)&1==1 ? 248 : 249` | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler.cpp:51-65` `requestNextChunk`：`if (index < 256) { chunk=list[index];
  send(RequestChunkPacket(chunk.x, chunk.y)); index++; position++; }`。
- `:67-80` `areAllChunksLoaded` = position >= 256；`isChunkLoaded(x,z)`：越界 LOGE **返回 true**，
  否则 `chunksLoaded[x*16+z]`。
- `:82-92` `onConnect`：`serverGuid=hostGuid; clearChunksLoaded(); send(LoginPacket(name,
  SharedConstants::NetworkProtocolVersion))`。
- `:625-641` `arrangeRequestChunkOrder`：`clearChunksLoaded()`；`cx=cz=CHUNK_CACHE_WIDTH/2`；
  有玩家时 `cx=floor(player.x/CHUNK_WIDTH)`（z 用 CHUNK_DEPTH）；`std::sort` 按
  `(ax*ax+ay*ay) < (bx*bx+by*by)`（`_ChunkSorter`）。
- `:643-651` `levelGenerated`：`this->level=level; send(ReadyPacket(READY_CLIENTGENERATION));
  arrangeRequestChunkOrder(); requestNextChunk();`。
- `:917-924` `clearChunksLoaded`：`list[i]={i/CHUNK_WIDTH, i%CHUNK_WIDTH}; chunksLoaded[i]=false`。
- `:403-428` `handle(UpdateBlockPacket*)`：`if (isChunkLoaded(x>>4, z>>4)) setTileAndData(x, y, z,
  transformToValidBlockId(blockId, x, y, z), blockData); else bufferedBlockUpdates.push(`setData=true`)`。
- `:459-603` `handle(ChunkDataPacket*)`：`getChunkSource()->create(x,z)`；`isEmpty()` 恒 false
  （LevelChunk.cpp:706）；每列读 1 字节 updateBits；置位 set 读 16B blocks + 8B data；
  setTileNoUpdate 用 transform 后的 id；data memcpy 到 `blockData.data[(col+(set<<4))>>1]`；
  `recalcHeight` 时 `setTilesDirty`（仅监听者通知）；`chunk->unsaved=false`；
  `chunksLoaded[x*16+z]=true`；若全加载 → 发 `ReadyPacket(READY_REQUESTEDCHUNKS)` 并回放缓冲更新
  （清空），否则 `requestNextChunk()`。
- `Tile.cpp:315-319` `transformToValidBlockId(blockId,x,y,z)`：`blockId!=0 && tiles[blockId]==NULL`
  → `((x+y+z)&1)==1 ? info_updateGame1(248) : info_updateGame2(249)`。
- `LevelConstants.h:6` `CHUNK_CACHE_WIDTH = 16`；`ClientSideNetworkHandler.h:100` `NumRequestChunks = 256`。

## 4. 映射设计

- `mc-net::client_handler`（新模块）：
  - `CHUNK_CACHE_WIDTH/NUM_REQUEST_CHUNKS`、`trait PacketSink { fn send(&mut self, Packet); }`、
    `IntPair`、`BufferedBlockUpdate`、`ClientSideNetworkHandler`；
  - 方法：`new/clear_chunks_loaded/is_chunk_loaded/are_all_chunks_loaded/request_next_chunk/
    arrange_request_chunk_order(player_pos)/on_connect(guid,name,sink)/level_generated(player_pos,sink)/
    handle_update_block(packet,&mut Level)/handle_chunk_data(packet,&mut Level,sink)`；
  - 发包走 `PacketSink`（`Packet` 枚举即 `crate::packet::Packet`，经 `Packet::write` 编码）。
- `mc-world::tile_table`（由 `extract_tiles.py` 生成）：新增 `transform_to_valid_block_id` 与
  `transform_to_valid_block_id_origin`。
- 差异：
  - 源构造未初始化 `requestNextChunkIndexList`/`chunksLoaded`（UB）→ Rust `new()` 直接按
    `clearChunksLoaded` 初始化；
  - 源 `std::sort` 不稳定，Rust 稳定排序（同距离平局顺序可能与 MSVC 不同）；
  - 源对 `chunksLoaded` 越界下标 / `ChunkData` 读越界是 UB → Rust 越界不标记、读失败填 0；
  - `level->setTilesDirty`（仅通知监听者）在 headless Level 无监听者，省略；
  - 其余依赖 `Minecraft` 的 handler（实体/容器/聊天等）留到后续卡。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 区块请求队列：clear / isChunkLoaded（含越界 true）/ areAllChunksLoaded / requestNextChunk（256 上限）
- [x] arrangeRequestChunkOrder：中心 + 玩家位置（含负坐标 floor）
- [x] onConnect 发 LoginPacket（协议版本 9/9）；levelGenerated 发 Ready + 首请求
- [x] UpdateBlock 已加载直写 / 未加载缓冲；非法 id 经 transform
- [x] ChunkData 解码：位图/方块/元数据/unsaved/chunksLoaded/Ready 全加载/缓冲回放/否则请求下一块
- [x] fmt / clippy / test 全绿

## 6. 差异记录

见 §4「差异」；另 `PacketSink` 只是 `IRakNetInstance::send` 的最小接口，完整 `IRakNetInstance`
（`getPeer`/`setIsLoggedIn`/`isConnected` 等）留到传输层卡。

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-net --lib` **27/27**（client_handler 8 项：排序/请求上限/越界/onConnect/levelGenerated/UpdateBlock/ChunkData/全加载 Ready） |
| 回归 | `mc-net` 7 个 golden 测试全绿；`mc-world` lib 82/82（tile_table 仅新增函数） |
| 生成器 | `extract_tiles.py` 重新生成 `tile_table.rs`（仅新增 transform 函数，tile golden 不变） |
| 后续 | PORT-NET-010 客户端其余 handler（依赖 `Minecraft` 状态）/ `ServerSideNetworkHandler` |
