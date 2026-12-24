---
id: PORT-NET-063
title: "阶段 3 接线：服务端 RequestChunk 处理（ChunkDataPacket 单播）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-005, PORT-NET-007, PORT-NET-010, PORT-WORLD-001]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：`ServerSideNetworkHandler::handle(RequestChunkPacket*)`（ServerSideNetworkHandler.cpp:369-396）：

- `if (!level) return;`；
- `LevelChunk* chunk = level->getChunk(packet->x, packet->z); if (!chunk) return;`；
- `ChunkDataPacket cpacket(chunk->x, chunk->z, chunk)` 经 `rakPeer->Send(..., source, false)` 单播给 source；
- 遍历 `chunk->getTileEntityMap()` 发送各 TileEntity 的 `getUpdatePacket()`（Rust TileEntity update packet 未移植，差异登记）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_request_chunk(None, source, packet, sink)` | 无包（源 :371-372） | L1 |
| chunk 不存在 | request (5,5) 无该 chunk | 无包（源 :376-377） | L1 |
| chunk 存在 | request (0,0)，chunk 已加载 | `send_to(source, ChunkData{x=chunk.entities.chunk_x, z=chunk.entities.chunk_z, chunk_data=encode_chunk_data(chunk.data, chunk.update_map)})`（源 :379-383） | L1 |
| 空 chunk | update_map 全零 | chunk_data = 256 字节（每列 1 字节位图 0），无方块/元数据段 | L1 |
| 有更新位 | `set_tile_and_data` 标记某段 | chunk_data 对该列位图置位并按 `(col + set<<4)` 写 16 字节方块 + 8 字节元数据 | L1 |
| tileEntities | chunk 有 tile entity | 源 :387-395 发送 TE update packet；Rust 未移植 → 不发（差异登记） | L1（差异） |
| 适配器转发 | `ServerNetworkCallback::handle_request_chunk` | 调 handler 并单播到 source | L1 |
| 端到端 | 登录后 client 发 RequestChunk(0,0) | server 回 ChunkData(0,0)，客户端回调 `handle_chunk_data` 收到且字节与服务端 encode 一致 | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(const RakNetGUID& source, RequestChunkPacket* packet)`（ServerSideNetworkHandler.cpp:369-396）：
  ```
  if (!level) return;
  LevelChunk* chunk = level->getChunk(packet->x, packet->z);
  if (!chunk) return;
  ChunkDataPacket cpacket(chunk->x, chunk->z, chunk);
  RakNet::BitStream bitStream;
  cpacket.write(&bitStream);
  rakPeer->Send(&bitStream, HIGH_PRIORITY, RELIABLE_ORDERED, 0, source, false);
  const LevelChunk::TEMap& teMap = chunk->getTileEntityMap();
  for (...) { if (Packet* p = te->getUpdatePacket()) { ... raknetInstance->send(source, p); } }
  ```
- `ChunkDataPacket(x, z, chunk)`（ChunkDataPacket.h:19-62）：写 `chunk->updateMap[i]` 位图，位图置位的 y 段写
  `setSize = LEVEL_HEIGHT/8 = 16` 字节方块 + `setSize>>1 = 8` 字节 4-bit 元数据。
  Rust 已有 `ChunkDataPacket::from_chunk(x, z, chunk_data, update_map)`（packet.rs:2191-2202）与 `encode_chunk_data`。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - `handle_request_chunk(&mut self, level: Option<&Level>, source: u64, packet: &RequestChunkPacket, sink: &mut dyn ServerPacketSink)`：
    `level?` → `level.chunks.get(&(packet.x, packet.z))` 缺失则返回 →
    `ChunkDataPacket::from_chunk(chunk.entities.chunk_x, chunk.entities.chunk_z, &chunk.data, &chunk.update_map)` → `sink.send_to(source, Packet::ChunkData(..))`；
  - `ServerNetworkCallback` 实现 `handle_request_chunk` 转发（`level` 可用时）。
- 差异（登记）：
  - 源 :387-395 的 TileEntity `getUpdatePacket` 发送未移植（Rust `ChunkEntities.tile_entities` 仅存档数据，无 TE 运行时包）；
  - 发送优先级/可靠性由 `ServerPacketSink` 抽象（集成测试用 `send_to` → `RakNetInstance::send_to` 默认 High/Reliable）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `handle_request_chunk` 覆盖 level 缺失 / chunk 缺失 / 存在并正确编码
- [x] 空 chunk 与有更新位的 chunk 字节一致（`from_chunk`）
- [x] `ServerNetworkCallback::handle_request_chunk` 转发
- [x] 端到端：登录后 client 请求 chunk 收到 ChunkData 字节一致
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 RequestChunk 处理 |
| 测试 | `mc-net --lib` **198/198**（新增 3：`handle_request_chunk_requires_level_and_existing_chunk`、`handle_request_chunk_encodes_update_map_sections`、`server_network_callback_forwards_request_chunk`）；`raknet_instance_handlers` **10/10**（新增 `request_chunk_returns_chunk_data_after_login`）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | `ChunkDataPacket::from_chunk` 以 `update_map` 位图决定写入段；空 chunk chunk_data 恰为 256 字节全零位图；有 1 段更新时为 256+16+8=280 字节 |
| 后续 | PORT-NET-064：服务端 MovePlayer/PlayerEquipment 或客户端 Message/Chat 记录 |
