---
id: PORT-NET-074
title: "阶段 3 接线：服务端 Animate 处理（自身玩家过滤 + 目标玩家校验 + Swing 触发 + 排除 source 转发）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-074.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-010, PORT-WORLD-034, PORT-NET-071]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：`ServerSideNetworkHandler::handle(const RakNetGUID& source, AnimatePacket* packet)`（ServerSideNetworkHandler.cpp:473-499）：

- `if (!level) return;`
- `if (minecraft->player && minecraft->player->entityId == packet->entityId) return;`
- `Entity* entity = level->getEntity(packet->entityId); if (!entity || !entity->isPlayer()) return;`
- `Player* player = (Player*) entity;`
- `switch (packet->action) { case AnimatePacket::Swing: player->swing(); break; default: LOGW("Unknown Animate action: %d\n", packet->action); break; }`
- `redistributePacket(packet, source);`

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_animate(None, ...)` | 无动作（源 :475-476） | L1 |
| 自身玩家过滤 | `local_player_entity_id == Some(packet.entity_id)` 且目标存在 | 直接 return：不 swing、不转发（源 :479-481） | L1 |
| 实体未命中 | entity_id 不存在 | return：不转发（源 :483-485） | L1 |
| 非玩家目标 | 命中 Mob（如 zombie）entity_id | `!isPlayer()` → return：不 swing、不转发（源 :484-485） | L1 |
| 命中 Player：Swing(1) | 玩家实体存在 | `player.mob.swing()`（swinging=true、swing_time=-1）→ `send_except(Animate, source)`（源 :490-492、:497） | L1 |
| 命中 Player：其它 action | 如 WAKE_UP(3) | 服务端 default `LOGW`（无行为）→ 不 swing，仍 `send_except(Animate, source)` | L1 |
| 适配器转发 | `ServerNetworkCallback::handle_animate` | 调 handler（level/sink + `local_player_entity_id` 注入） | L1 |
| 端到端 | 登录 + Ready 后 client 发 Animate(eid, Swing) | 服务端玩家 `swing_time=-1`、swinging=true；except 记录 (2002, Animate(pkt)) | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(AnimatePacket*)`（:473-499）。
- `AnimatePacket`（AnimatePacket.h:6-44）：`int entityId; char action;`，常量 `Swing = 1`、`WAKE_UP = 3`；线上顺序 action → entityId。
- `Entity::isPlayer()`（Player.cpp:791 返回 true；基类 false）。
- `Mob::swing()`（Mob.cpp:1094-1099）：`if (!swinging || swingTime >= 3 || swingTime < 0) { swingTime = -1; swinging = true; }`。
- `redistributePacket(packet, source)`（:118-124）：`Send(packet->write, priority, reliability, 0, fromPlayer, true)` → 排除 fromPlayer 广播给其余客户端（Rust `ServerPacketSink::send_except`）。
- 注意：服务端 Animate 的 switch 仅处理 `Swing`；`WAKE_UP` 仅在客户端处理器（ClientSideNetworkHandler.cpp:755-782）处理（`stopSleepInBed(false,false,false)`）。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - 新增 `ServerSideNetworkHandler::handle_animate(&mut self, level: Option<&mut Level>, source: u64, packet: &AnimatePacket, sink: &mut dyn ServerPacketSink, local_player_entity_id: Option<i32>)`：
    - `level?`；`local_player_entity_id == Some(packet.entity_id)` → return；
    - 在 `level.entities`（players）中按 `entity_id` 找 → 未命中 return；
    - `packet.action == AnimatePacket::SWING` → `player.mob.swing()`；
    - `sink.send_except(Packet::Animate(packet.clone()), source)`；
  - `ServerNetworkCallback` 增 `pub local_player_entity_id: Option<i32>`（默认 `None` = 源 `minecraft->player == NULL`），实现 `NetEventCallback::handle_animate` 转发。
- 差异（登记）：
  1. 源 `level->getEntity(entityId)` + `entity->isPlayer()` 统一实体表；Rust 只在 `level.entities`（players 列表）查找（找不到等价非玩家/不存在）。
  2. 源 default 分支 `LOGW("Unknown Animate action: %d\n")` 为日志（非可观测行为）→ Rust 只对 Swing 做处理，其它 action 无动作后照常转发。
  3. 源 `minecraft->player` 以 `local_player_entity_id` 注入（`None` = NULL，即不启用自身过滤）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `handle_animate` 覆盖 level 缺失 / 自身玩家过滤 / 实体未命中 / 非玩家目标 / Swing / 其它 action
- [x] Swing 触发 `Mob::swing`（swinging=true、swing_time=-1）并 `send_except(packet, source)`
- [x] 其它 action 不 swing 但仍转发
- [x] `ServerNetworkCallback::handle_animate` 转发（含 local_player_entity_id 注入）
- [x] 端到端：登录 + Ready 后 client 发 Animate(Swing) → 服务端 swing + except 记录
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 Animate 处理 |
| 测试 | `mc-net --lib` **226/226**（新增 2：`handle_animate_validates_level_target_and_local_player`、`server_network_callback_forwards_animate`）；`raknet_instance_handlers` **21/21**（新增 `server_animate_swings_player_and_redispatches_after_login`）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | 服务端 Animate 只对 `Swing(1)` 调 `player->swing()`；`WAKE_UP(3)` 是客户端专用（服务端 default LOGW 但仍转发）；仅当目标是玩家且非 `minecraft->player` 自身时才转发 `send_except(Animate, source)`；未命中/非玩家不转发。 |
| 后续 | PORT-NET-075：客户端 Animate（ClientSideNetworkHandler.cpp:755-782，含 WAKE_UP→stopSleepInBed 差异）或服务端 PlayerAction/Interact（待选） |