---
id: PORT-NET-064
title: "阶段 3 接线：服务端 MovePlayer 处理（getEntity + lerpTo + 清零速度 + 转发）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-007, PORT-NET-010, PORT-WORLD-032, PORT-NET-061]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：`ServerSideNetworkHandler::handle(MovePlayerPacket*)`（ServerSideNetworkHandler.cpp:328-341）：

- `if (!level) return;`；
- `if (Entity* entity = level->getEntity(packet->entityId))`；
- `entity->xd = entity->yd = entity->zd = 0;`；
- `entity->lerpTo(packet->x, packet->y, packet->z, packet->yRot, packet->xRot, 3);`
  （源 Entity::lerpTo :764-768 忽略 steps，仅 setPos/setRot）；
- `redistributePacket(packet, source);`（广播给除 source 外）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_move_player(None, source, pkt, sink)` | 无包、无变化（源 :330） | L1 |
| 未知 entity_id | `getEntity` 不命中 | 无包、无变化（源 :333） | L1 |
| 命中玩家 | 存在 entity_id 对应 Player | xd/yd/zd 清零；`lerp_to(x,y,z,y_rot,x_rot)` → set_pos/set_rot；`sink.send_except(MovePlayer, source)` | L1 |
| 命中 Mob / ItemEntity | 存在对应实体 | 同上（Rust 按 players→mobs→item_entities 查找） | L1 |
| 转发排除 source | 命中 | `send_except(packet, source)`（源 :339 `redistributePacket(packet, source)`） | L1 |
| 适配器转发 | `ServerNetworkCallback::handle_move_player` | 调 handler（level 注入） | L1 |
| 端到端 | 登录 + Ready 后 client 发 MovePlayer(自身实体) | 服务端玩家位置/朝向更新、速度清零；`except` 记录 (source, MovePlayer) | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(const RakNetGUID& source, MovePlayerPacket* packet)`（:328-341）：
  ```
  if (!level) return;
  if (Entity* entity = level->getEntity(packet->entityId)) {
      entity->xd = entity->yd = entity->zd = 0;
      entity->lerpTo(packet->x, packet->y, packet->z, packet->yRot, packet->xRot, 3);
      redistributePacket(packet, source);
  }
  ```
- `Entity::lerpTo(x, y, z, yRot, xRot, steps)`（Entity.cpp:764-768）：忽略 steps，仅 `setPos(x,y,z); setRot(yRot,xRot);`
- `Level::getEntity(int entityId)`（Level.cpp:1032-1045）：`entityIdLookup.find(entityId)`（所有实体统一表）。
- `redistributePacket(packet, fromPlayer)`（:118-124）：`Send(..., fromPlayer, true)` 排除 fromPlayer。
- `MovePlayerPacket`（MovePlayerPacket.h:6-50）：entityId,x,y,z,yRot,xRot。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：`get_entity_mut(&mut self, entity_id: i32) -> Option<&mut Entity>`：
  Rust Level 分表存储 players / mobs / item_entities，按此顺序查 `entity_id`（差异登记：无统一 entityIdLookup）。
- `crates/mc-net/src/server_handler.rs`：
  - `handle_move_player(&mut self, level: Option<&mut Level>, source, packet, sink)`：
    `level?` → `level.get_entity_mut(packet.entity_id)?` → 速度清零 → `lerp_to(packet.x, packet.y, packet.z, packet.y_rot, packet.x_rot)` →
    `sink.send_except(Packet::MovePlayer(packet.clone()), source)`；
  - `ServerNetworkCallback` 实现 `handle_move_player` 转发。
- 差异（登记）：
  - `lerpTo` 的 `steps` 参数在源实现中未使用（Rust `lerp_to` 无该参数，等价）；
  - Rust `Level` 无统一 `entityIdLookup`，按 players → mobs → item_entities 查找；
  - 源 `getEntity` 查找所有实体（含其他类型），Rust 仅这三类。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level::get_entity_mut` 覆盖三类实体与未命中
- [x] `handle_move_player` 覆盖 level 缺失 / 未命中 / 命中清零速度+lerp_to+转发
- [x] 适配器转发
- [x] 端到端：登录 + Ready 后 client 发 MovePlayer → 服务端实体更新 + except 广播记录
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 MovePlayer 处理 |
| 测试 | `mc-net --lib` **201/201**（新增 3：`handle_move_player_requires_level_and_known_entity`、`handle_move_player_finds_mobs_and_item_entities`、`server_network_callback_forwards_move_player`）；`raknet_instance_handlers` **11/11**（新增 `move_player_updates_entity_and_redispatches`）；`mc-world` golden_level **23/23**（新增 `level_get_entity_mut_finds_players_mobs_and_items`）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net -p mc-world --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | 源 `Entity::lerpTo` 的 `steps` 参数未使用（仅 setPos/setRot）；`MovePlayer` 命中后先清零速度再 lerp_to，再 `send_except(source)` 广播；未命中时不转发 |
| 后续 | PORT-NET-065：服务端 PlayerEquipment 或 RemoveBlock 处理 |
