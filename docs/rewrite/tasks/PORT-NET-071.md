---
id: PORT-NET-071
title: "阶段 3 接线：服务端 EntityEvent 处理（getEntity + handleEntityEvent + 服务端广播/掉落适配）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-071.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-010, PORT-WORLD-033, PORT-WORLD-036, PORT-NET-070]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：`ServerSideNetworkHandler::handle(const RakNetGUID& source, EntityEventPacket* packet)`（ServerSideNetworkHandler.cpp:534-539）：

- `if (!level) return;`；
- `if (Entity* e = level->getEntity(packet->entityId)) e->handleEntityEvent(packet->eventId);`（虚分派，复用 PORT-NET-070 已实现的 Mob/Player 子集）。

服务端副作用适配：
- `Level::broadcastEntityEvent(Entity*, char)`（Level.cpp:2064-2069）：`raknetInstance->send(packet)` → 广播 `EntityEventPacket` 给所有客户端；
- `Entity::spawnAtLocation(int resource, int count, float yOffs)`（Entity.cpp:899-917）：在实体坐标生成 ItemEntity、`throwTime = 10`、加入 Level；
- 服务端 `Level::playSound` 无监听者覆写（ServerSideNetworkHandler 只覆写 tileChanged/levelEvent/tileEvent，LevelListener.h:31 默认空）→ no-op。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_entity_event(None, ...)` | 无动作（源 :535） | L1 |
| 实体未命中 | entity_id 不存在 | 无动作（源 :537） | L1 |
| 命中 Player：HURT | 服务端 level 的玩家 | 重置 `walk_anim_speed/invulnerable_time/hurt_time/hurt_duration/hurt_dir`；`hurt(NULL,0)` 因 invulnerable 已满且 dmg 0 <= last_hurt 0 早退；无广播（与 PORT-NET-070 一致） | L1 |
| 命中 Player：DEATH | 服务端 level 的玩家 | `health=0`；`die(NULL)` 非客户端分支：掉落遍历（当前 death_loot=0 无掉落）+ `broadcastEntityEvent(DEATH)` → `send_all(EntityEventPacket(entityId, 3))` | L1 |
| 命中 Mob：HURT/DEATH | 服务端 level 的 Mob | 同上（经 `Mob::handle_entity_event`） | L1 |
| 命中 ItemEntity | item entity id | `Entity::handleEntityEvent` 基类空 → 无动作 | L1 |
| 服务端适配器 | `ServerMobLevel` | `spawn_at_location` 记录 spawn 请求（落盘时实体坐标 + throw_time=10）；`broadcast_entity_event` → `send_all(EntityEventPacket)`；`play_sound` no-op；`is_client_side=false` | L1 |
| 适配器转发 | `ServerNetworkCallback::handle_entity_event` | 调 handler（level/sink/event_random 注入） | L1 |
| 端到端 | 登录 + Ready 后 client 发 EntityEvent(HURT/DEATH) | 服务端玩家状态更新；DEATH 广播 EntityEvent 包（all） | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(const RakNetGUID& source, EntityEventPacket* packet)`（:534-539）：`if (!level) return; if (Entity* e = level->getEntity(packet->entityId)) e->handleEntityEvent(packet->eventId);`——注意不校验 source 归属。
- `EntityEventPacket`（EntityEventPacket.h:6-38）：`entityId`、`eventId`（unsigned char）。
- `Level::broadcastEntityEvent`（Level.cpp:2064-2069）：`if (isClientSide) return; EntityEventPacket packet(e->entityId, eventId); raknetInstance->send(packet);` → 服务器模式下 `send(packet)` 广播给所有客户端（同 displayGameMessage 的 sink.send_all）。
- `Entity::spawnAtLocation`（Entity.cpp:899-918）：`new ItemEntity(level, x, y + yOffs, z, ItemInstance(resource, count, 0)); ie->throwTime = 10; level->addEntity(ie);`。
- `ItemEntity::ItemEntity(Level*, x, y, z, item)`（ItemEntity.cpp:12-34）：`Mth::random()` 决定 bobOffs/yRot/xd/zd；Rust `ItemEntity::new_at` 已移植（随机经注入）。
- `Mob::handleEntityEvent`（Mob.cpp:988-1005）与 `Player::handleEntityEvent`（Player.cpp:825-831）见 PORT-NET-070。
- `Entity::handleEntityEvent` 基类空（Entity.h:101）。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - 新增私有适配器 `ServerMobLevel<'a> { sink: &'a mut dyn ServerPacketSink, entity_id: i32, spawns: Vec<(i32, i32, i32)> }` 实现 `MobLevel`：
    - `broadcast_entity_event(event)` → `sink.send_all(Packet::EntityEvent(EntityEventPacket { entity_id, event_id: event as u8 }))`；
    - `spawn_at_location(item_id, count, aux)` → push 到 `spawns`（handler 在实体事件处理后按实体位置 `level.spawn_item(...)` 落盘并设 `throw_time = 10`，对应源 `Entity::spawnAtLocation`）；
    - `play_sound` → no-op（服务端无监听者）；`award_kill_score` → no-op（源 die(NULL)：source==NULL 不调用）；`is_client_side() -> false`。
  - `ServerSideNetworkHandler::handle_entity_event(&mut self, level: Option<&mut Level>, _source: u64, packet, sink, random)`：
    - level 缺失 return；按 players → mobs 查找（`get_entity_mut` 同序）；命中 Player/Mob 时 clone 出来调用 `handle_entity_event(event_id, &mut ServerMobLevel, random)`，再写回；
    - 处理 spawns：按实体坐标 `level.spawn_item(x, y, z, item_id, count, aux, random)` 并设 `throw_time = 10`；
    - item_entities 命中基类空操作。
  - `ServerNetworkCallback` 增 `pub event_random: Random`（默认 `Random::new(0)`），实现 `NetEventCallback::handle_entity_event` 转发。
- 差异（登记）：
  1. `MobLevel::play_sound(name)` 仅保留音名（既有简化）；服务端无音频监听者。
  2. 源 `Entity::spawnAtLocation` 的 ItemEntity 构造用 `Mth::random()` 全局随机 → Rust 经 `random` 参数注入，测试默认 `Random::new(0)`。
  3. 当前 Rust `Mob::death_loot()` 恒 0（PORT-WORLD-039 子类数据未接线到 die），因此服务端 DEATH 的掉落实测为空；`ServerMobLevel::spawn_at_location` 落盘路径以单测直接覆盖适配器。
  4. 源 `Mob::dropDeathLoot` 用 `this->random.nextInt(3)`；Rust 既有 `drop_death_loot` 用 `Random::new(0)`（既有差异，本卡不改）。
  5. 源 `ServerSideNetworkHandler` 是 LevelListener 但未覆写 `playSound` → 服务端声音本无输出；一致。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `handle_entity_event` 覆盖 level 缺失 / 未命中 / Player / Mob / ItemEntity
- [x] HURT 早退路径（无广播）与 DEATH 服务端分支（health=0 + 广播 EntityEventPacket）
- [x] `ServerMobLevel` 适配器：spawn 记录 + broadcast 广播 + is_client_side=false
- [x] `ServerNetworkCallback::handle_entity_event` 转发
- [x] 端到端：登录 + Ready 后 client 发 EntityEvent(HURT/DEATH) → 服务端状态 + 广播
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 EntityEvent 处理 |
| 测试 | `mc-net --lib` **218/218**（新增 3：`handle_entity_event_requires_level_and_dispatches_to_entities`、`server_mob_level_adapter_records_spawns_and_broadcasts_events`、`server_network_callback_forwards_entity_event`）；`raknet_instance_handlers` **18/18**（新增 `server_entity_event_updates_player_and_broadcasts_death`）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | 服务端 DEATH 走 `Mob::die` 非客户端分支：dropDeathLoot（当前 `death_loot()` 恒 0 → 无实际掉落）+ `Level::broadcastEntityEvent` → `send_all(EntityEventPacket(entityId, 3))`；HURT 因 `invulnerable_time` 置满 + `dmg(0) <= last_hurt(0)` 早退无广播；服务端适配器 `ServerMobLevel` 收集 spawn 请求，handler 以实体坐标 `level.spawn_item` 落盘并设 `throw_time = 10`（源 `Entity::spawnAtLocation`） |
| 后续 | PORT-NET-072：服务端 RemoveBlock（ServerSideNetworkHandler.cpp:343-367） |