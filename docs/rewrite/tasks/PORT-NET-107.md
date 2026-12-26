---
id: PORT-NET-107
title: "ADR-002 阶段 4b-3b：服务端实体 tick 接线（tick_entities_only 接入 NetServer + sendEntityData 脏数据广播 + tick 顺序分段）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/src/server_level.rs
  - crates/mc-server/src/net_server.rs
  - crates/mc-server/tests/net_server_loopback.rs
  - docs/rewrite/tasks/PORT-NET-107.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-106, PORT-NET-095, PORT-NET-099]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

把 PORT-NET-095/099 已实现但未接入主循环的 `ServerSideNetworkHandler::tick_entities`（实体 tick + 掉落/AddEntity/RemoveEntity/Explode 广播）
接进 `NetServer::tick`，补上源 `Level::tick` 末尾的 `sendEntityData`（dirty `SynchedEntityData` → `SetEntityDataPacket` 广播），
并把 tick 顺序按源 `Minecraft::tick` 分为：`runEvents` → `level->tickEntities()`（`Player::tick` 睡眠子集 → 实体 tick/广播 → `ServerPlayer::tick`）→ `level->tick()`（`ServerLevel::tick`）。

源路径：
- `cpp/handheld/src/client/Minecraft.cpp:552-572`（`level->tickEntities(); level->tick();`）；
- `cpp/handheld/src/world/level/Level.cpp:1330-1429`（`tickEntities`：`tick(e)` → removed 清理/`entityIdLookup`/`pendingRemovedEntities` → tileEntities）；
- `cpp/handheld/src/world/level/Level.cpp:236-244`（`Level::tick` 末尾 `sendEntityData`：`data && data->isDirty()` → `SetEntityDataPacket(e->entityId, *data)` 广播）；
- `cpp/handheld/src/network/packet/SetEntityDataPacket.h:18-23`（构造 `packedItems(entityData.packDirty())`）；
- `cpp/handheld/src/world/entity/SynchedEntityData.cpp:27-42`（`packDirty`：清每个 item dirty 与 `_isDirty`）；
- `cpp/handheld/src/server/ServerPlayer.cpp:50-65`（`super::tick()` 在 ServerPlayer 追加逻辑前）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| tick_entities_only | `level.time` 与实体状态 | 执行实体 tick（players baseTick / items / mobs / PrimedTnt / FallingTile）与广播，**不**调用 `level.tick()`（`level.time` 不变） | L1 |
| tick_entities（兼容入口） | 同既有测试 | 行为不变（`tick_entities_only` + `level.tick()`） | L1 |
| sendEntityData（dirty） | 玩家/生物 `entity_data` 有 dirty 项 | 广播 `SetEntityDataPacket{id, packed_items=dirty 项}`；dirty 项与 `_isDirty` 清除；下 tick 无包 | L1 |
| sendEntityData（clean） | `entity_data` 无 dirty | 不广播；`pack_dirty` 不产生项 | L1 |
| NetServer tick 顺序 | 每 tick | `run_events` → `tick_player_sleep` → `handler.tick_entities_only` → `tick_server_players` → `update_sleeping_player_list` → `server_level.tick` → `flush_outgoing` | L1 |
| 端到端 | 登录+Ready 后把服务端玩家 `entity_data` 置脏 | 客户端经真实 UDP 收到 `SetEntityData`（entityId = 玩家 entityId，含更新项）；服务端 dirty 清除 | L1 |

## 3. 源行为笔记

- 源 `Level::tickEntities`：遍历 `entities` 单表；`!removed` → `tick(e)`；`removed && (!isPlayer() || reallyRemoveIfPlayer)` → 从 chunk/`entityIdLookup`/`entities` 移除 + 记入 `pendingRemovedEntities`（玩家延迟 16 tick 删除）；之后 tick tileEntities；
- 源 `Level::tick` 末尾：`for (entities) { data = e->getEntityData(); if (data && data->isDirty()) { SetEntityDataPacket(e->entityId, *data) → 广播; } }`；`SetEntityDataPacket` 构造调用 `packDirty()`（清 dirty）；ItemEntity 的 `getEntityData()` 为 NULL → 跳过；
- 源 `Player::tick` 睡眠分支在 `super::tick()` 之前（PORT-NET-106 `tick_sleep`）；`ServerPlayer::tick` 的 `useItemDuration--`/`_sentHealth` 在 `super::tick()` 之后（PORT-NET-105）；
- 源 `Minecraft::tick` 顺序：`raknetInstance->runEvents` → …… → `level->tickEntities()` → `level->tick()`。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：抽出 `fn tick_entities_inner(&self, level, sink, random, advance_level: bool)`；保留 `pub fn tick_entities`（`advance_level=true`，既有调用面/测试不变）；新增 `pub fn tick_entities_only`（`advance_level=false`，不调 `level.tick()`）；
- `crates/mc-net/src/server_level.rs`：`tick` 在 `level.tick()` 之后调用私有 `send_entity_data(level, sink)`（players 的 `mob.entity_data` 与 mobs 的 `entity_data` 按 `is_dirty()` → `pack_dirty()` → `SetEntityDataPacket` 广播）；
- `crates/mc-server/src/net_server.rs`：新增 `tick_player_sleep()`（把 `Player::tick_sleep` 从 `tick_server_players` 拆出，顺序在实体 tick 之前）；`NetServer::tick`：`run_events` → `tick_player_sleep` → `handler.tick_entities_only(&mut level, &mut sink, &mut level.random)` → `tick_server_players`（仅 `ServerPlayer::tick`）→ `update_sleeping_player_list` → `server_level.tick` → `flush_outgoing`；
- 测试：`server_handler` 单测 +1（`tick_entities_only` 不推进 time）；`server_level` 单测 +2（dirty 广播并清 / clean 无包）；`mc-server` 集成 +1（真实 UDP SetEntityData）。

差异登记：
1. 源 `tickEntities` 单表插入序；Rust 分表（players → items → mobs → primed_tnts → falling_tiles，既有差异）；
2. 源 tileEntities tick（Level.cpp:1405-1429）未接（后续卡）；`pendingRemovedEntities` 16 tick 延迟、`entityIdLookup`、`pendingPlayerRemovals`、Zombie `setUseNewAi(false)` 未建模（既有差异）；
3. `sendEntityData` 顺序：源单表 → Rust players → mobs（既有分表差异）；源 `getEntityData()` NULL 的实体跳过（Rust ItemEntity 无 `entity_data` 字段 → 跳过等价）；
4. `tick_entities_only` 的 `spawn_item` 落盘先于 `level.tick()`（原 `tick_entities` 是 `level.tick()` 之后；广播顺序不变，仅相对时间/计划刻顺序差异）；
5. 源 `Level::tickEntities` 内 `Player::tick` 的 `super::tick()`（Mob::tick）未移植，Rust 以 `base_tick` 子集表达（既有差异，PORT-NET-091 起）；
6. 实体 tick 随机源用 `level.random`（源 `Level::random`）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `tick_entities_only` 与 `tick_entities` 拆分且兼容既有行为；
- [x] `sendEntityData` dirty 广播与清除；
- [x] `NetServer::tick` 按源顺序接入实体 tick（含 4b-2 玩家 tick 拆分）；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3b：实体 tick 接线与 sendEntityData |
| 拆改 | `server_handler.rs`：`tick_entities_inner(advance_level)`；`tick_entities`（`advance=true`，既有调用面/测试不变）+ 新 `tick_entities_only`（`false`，不调 `level.tick()`） |
| 新行为 | `ServerLevel::tick` 增 `send_entity_data`：players 的 `mob.entity_data` 与 mobs 的 `entity_data` 的 `is_dirty()` → `pack_dirty()` → 广播 `SetEntityDataPacket{id, packed_items}` 并清 dirty（源 `Level.cpp:236-244` + `SetEntityDataPacket` 构造的 `packDirty`） |
| NetServer 顺序 | `run_events` → `tick_player_sleep` → `handler.tick_entities_only(level, sink, level.random)` → `tick_server_players`（仅 `sentHealth`/`useItemDuration`）→ `update_sleeping_player_list` → `server_level.tick` → `flush_outgoing` |
| 测试 | `mc-net --lib` **300/300**（+1 `tick_entities_only_does_not_advance_level_time`、+1 `tick_broadcasts_dirty_entity_data_and_clears_it`）；`mc-server` `net_server_loopback` **11/11**（+1 `server_entity_data_sync_reaches_client`：Ready 后置 flag dirty → 客户端真实 UDP 收到 `SetEntityData` 且 dirty 清除）；`cargo test -j 2 -p mc-net -p mc-server` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) `tick_entities` 原本内部调 `level.tick()`；NetServer 接入 `ServerLevel::tick` 后会双倍推进 → 拆 `tick_entities_only`（兼容入口保留）；(2) 源 `Level::tick` 末尾 `sendEntityData` 在 `super::tick()` 内、`allPlayersSleeping` 跳夜之前 → 本卡放在 `level.tick()` 之后、跳夜之前；(3) `SynchedEntityData::pack_dirty` 已在 sync 层实现（含清 dirty）；(4) ItemEntity 无 `entity_data`（源 `getEntityData()` 为 NULL）→ 跳过；(5) `level.random` 作为实体 tick 随机源（源 `Level::random`） |
| 后续 | PORT-NET-108：4b-3c mob spawner / `tickTiles` / `ChunkSource::tick` / tileEntities tick |

