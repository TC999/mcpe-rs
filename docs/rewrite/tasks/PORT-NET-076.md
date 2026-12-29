---
id: PORT-NET-076
title: "阶段 3 接线：服务端/客户端 Respawn 处理（复用 handle_respawn_common：moveTo + reset + resetPos；服务端排除 source 转发）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-076.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-007, PORT-NET-008, PORT-NET-009, PORT-NET-010, PORT-WORLD-036]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：

- 服务端 `ServerSideNetworkHandler::handle(const RakNetGUID& source, RespawnPacket* packet)`（ServerSideNetworkHandler.cpp:558-564）：
  - `if (!level) return;`
  - `NetEventCallback::handle(level, source, packet);`
  - `redistributePacket(packet, source);`
- 客户端 `ClientSideNetworkHandler::handle(const RakNetGUID& source, RespawnPacket* packet)`（ClientSideNetworkHandler.cpp:812-818）：
  - `if (level) { NetEventCallback::handle(level, source, packet); }`（不转发）
- `NetEventCallback::handle(Level*, const RakNetGUID&, RespawnPacket*)`（NetEventCallback.cpp:59-67，Rust 既有 `handle_respawn_common`）：
  - `Player* p = findPlayer(level, packet->entityId, NULL);`
  - `if (p) { p->moveTo(packet->x, packet->y, packet->z, p->yRot, p->xRot); p->reset(); p->resetPos(true); }`

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 服务端 level 缺失 | `handle_respawn(None, ...)` | 无动作、不转发（源 :560） | L1 |
| 服务端 entity_id 未命中 | 无对应玩家 | 玩家不变；**仍** `send_except(Respawn, source)`（源 :562-563：redistribute 在 common 外） | L1 |
| 服务端命中玩家 | 玩家实体存在 | `moveTo(packet.x/y/z, 原 yRot, 原 xRot)` → `reset()` → `resetPos(true)`：位置=packet、`y_rot` 保留、`x_rot=0`、速度清零、`health=20`、`death_time=0`、`score=0`；随后 `send_except(Packet::Respawn(pkt), source)` | L1 |
| 客户端 level 缺失 | `handle_respawn(None, ...)` | 无动作（源 :814 `if (level)`） | L1 |
| 客户端 entity_id 未命中 | 无对应玩家 | 无动作 | L1 |
| 客户端命中玩家 | 玩家实体存在 | 同 common 逻辑（位置/旋转/速度/health/score 复位）；不向任何 sink 转发 | L1 |
| 适配器转发（服务端） | `ServerNetworkCallback::handle_respawn` | 调 handler（level/sink 注入） | L1 |
| 适配器转发（客户端） | `ClientNetworkCallback::handle_respawn` | 调 handler（level 注入） | L1 |
| 端到端（服务端） | 登录 + Ready 后 client 发 Respawn(eid) | 服务端玩家 pos 变为包值、health 20；except 记录 (2002, Respawn(pkt)) | L1 |
| 端到端（客户端） | 登录后 server 单播 Respawn(id=50) | client 玩家 pos 变为包值、health 20 | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(RespawnPacket*)`（:558-564）：level 判空 → `NetEventCallback::handle(level, source, packet)` → `redistributePacket(packet, source)`（排除 source 广播 `RespawnPacket`）。
- `ClientSideNetworkHandler::handle(RespawnPacket*)`（:812-818）：`if (level) NetEventCallback::handle(level, source, packet);`——无转发、无 level 时空操作。
- `NetEventCallback::handle(Level*, source, RespawnPacket*)`（NetEventCallback.cpp:59-67）：`findPlayer(level, packet->entityId, NULL)`（忽略 source）；命中 → `p->moveTo(x, y, z, p->yRot, p->xRot); p->reset(); p->resetPos(true);`。
- `RespawnPacket`（RespawnPacket.h）：fields entityId, x, y, z（Rust `packet.rs:784-789`）。
- `Player::reset()`：`mob.reset()`（Entity::reset + Mob::_init：health=10/lastHurt=0/deathTime=0/hurtTime=0/...）+ `Player::init()`（oBob/bob=0、swinging=false、swingTime=0、score=0）。
- `Player::resetPos(true)`（Player.cpp:388-404）：非睡眠 → `heightOffset=1.62; setSize(0.6,1.8); Entity::resetPos`（向上找无碰撞位置、xd/yd/zd=0、xRot=0）；`clearMore` → `health=getMaxHealth()(20); deathTime=0; playerIsSleeping=false`。
- Rust `handle_respawn_common`（PORT-NET-008/053 既有）已实现上述 common 逻辑：按 players 表 `entity_id` 查找、clone → `move_to(x,y,z,原 y_rot,原 x_rot)` → `reset()` → `reset_pos(level,true)` → 写回。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - 新增 `ServerSideNetworkHandler::handle_respawn(&mut self, level: Option<&mut Level>, source: u64, packet: &RespawnPacket, sink: &mut dyn ServerPacketSink)`：`level?` → `handle_respawn_common(level, source, packet)` → `sink.send_except(Packet::Respawn(packet.clone()), source)`；
  - `ServerNetworkCallback` 实现 `NetEventCallback::handle_respawn` 转发。
- `crates/mc-net/src/client_handler.rs`：
  - 新增 `ClientSideNetworkHandler::handle_respawn(&mut self, level: Option<&mut Level>, source: u64, packet: &RespawnPacket)`：`level?` → `handle_respawn_common(level, source, packet)`；
  - `ClientNetworkCallback` 实现 `NetEventCallback::handle_respawn` 转发。
- 复用既有 `crate::net_event_callback::handle_respawn_common`（不修改其实现）。
- 差异（登记）：
  1. 源 `findPlayer` 走 `Level::getEntity` 的 `entityIdLookup`；Rust `handle_respawn_common` 在 `level.entities`（players）中按 entity_id 查找（PORT-NET-053 既有差异，本卡沿用）；
  2. `moveTo` 之后 `resetPos` 的碰撞上移在当前空世界/测试环境无碰撞 → 位置保持 packet 值；真实含方块地形的行为由 `Entity::reset_pos`/`CollisionLevel` 实现（PORT-WORLD 既有）；
  3. 源客户端 level 缺失时避免解引用（`if (level)`）；Rust `level?` 等价。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 服务端 `handle_respawn`：level 缺失 / entity 未命中仍转发 / 命中复位+转发
- [x] 客户端 `handle_respawn`：level 缺失 / 未命中 / 命中复位且不转发
- [x] 两端适配器 `handle_respawn` 转发
- [x] 端到端：服务端收 client Respawn 并 except 转发；client 收 server 单播 Respawn 更新玩家
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端/客户端 Respawn 处理 |
| 测试 | `mc-net --lib` **232/232**（新增 4：`handle_respawn_moves_resets_and_redispatches`、`server_network_callback_forwards_respawn`、`handle_respawn_moves_and_resets_client_player`、`client_network_callback_forwards_respawn`）；`raknet_instance_handlers` **24/24**（新增 `server_respawn_moves_player_and_redispatches_after_login`、`client_respawn_moves_and_heals_player_after_login`）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | 服务端 Respawn 在 `handle_respawn_common` 外**无条件** `redistributePacket`（entity 未命中也会转发）；客户端 Respawn 不转发；`resetPos(true)` 后 `x_rot` 被清零（Entity::resetPos）、`y_rot` 保留包前值、`health=20`、`score=0`、速度清零；两端共用既有 `handle_respawn_common`。 |
| 后续 | PORT-NET-077：客户端 Animate（含 WAKE_UP→stopSleepInBed 子集）或服务端 PlayerAction/Interact（待选） |