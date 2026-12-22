---
id: PORT-NET-008
title: "NetEventCallback 接口与公共处理器（findPlayer / 重生，M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/net_event_callback.rs
  - crates/mc-net/src/packet/registry.rs
  - crates/mc-net/src/lib.rs
  - crates/mc-world/src/entity/mod.rs
  - crates/mc-world/src/entity/player.rs
depends_on: [PORT-NET-007]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

移植 `NetEventCallback` 事件接口（48 个包 `handle` + 生命周期回调，默认空实现）与
`NetEventCallback.cpp` 的公共逻辑（3 个 `findPlayer` 重载 + 公共 `RespawnPacket` 处理），
并把 `Packet::handle(source, callback)` 虚分发接到 Rust 枚举上；补齐依赖的
`Entity::resetPos` / `Player::resetPos` / `Player::owner` / `Player::isSleeping`。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 接口默认实现 | 空回调 | 任意包 `Packet::handle` | 不产生副作用（源虚函数空实现） | L1 |
| `Packet::handle` 分发 | 自定义回调 | 各变体 | 调到对应 `handle_<packet>`，携带 `source` 与包字段 | L1 |
| PosRot 分发 | - | `MoveEntityPacketPosRot` | 按基类 `MoveEntityPacket` 交给 `handle_move_entity`（`has_rot=true` 字段保留） | L1 |
| `find_player_by_entity_id` | 有玩家 | entityId 命中/未命中 | 命中返回玩家；否则 None | L1 |
| `find_player_by_source` | 有玩家 | guid | 比较 `Player.owner == source` | L1 |
| `find_player(3 参)` | - | entityId + source | entityId != -1 先按 id；找不到再按 source；都无 → None | L1 |
| 公共重生 | 玩家存在 | RespawnPacket | `move_to(x,y,z,y_rot,x_rot)` → `reset()` → `reset_pos(true)` | L1 |
| 公共重生（无玩家） | - | 未知 entityId | 无副作用 | L1 |
| `Entity::reset_pos` | y>0 | 碰撞方块 | 逐格上移直到 bb 无碰撞；清 xd/yd/zd、x_rot | L1 |
| `Player::reset_pos` | 未睡眠 | clearMore=true | heightOffset=1.62、setSize(0.6,1.8)、Entity::reset_pos、invisible=false、补血/清 deathTime/清睡眠；睡眠时跳过前半段 | L1 |
| `Player.owner` | - | guid | 单机默认 0（`RakNetGUID()` 默认 `g=0`） | L1 |

## 3. 源行为笔记

- `NetEventCallback.h:77-164`：`levelGenerated(Level*)`、`onConnect(hostGuid)`、
  `onUnableToConnect()`、`onNewClient(clientGuid)`、`onDisconnect(guid)`，以及 **48 个**活跃的
  `handle(const RakNetGUID&, XPacket*)` 重载（`TeleportEntityPacket` 被注释）；全部默认空实现。
  `RespawnPacket` 有两个重载：2 参空实现（包分发用）与 3 参公共实现（`NetEventCallback.cpp:59-67`）。
- `NetEventCallback.cpp:33-42` `findPlayer(level, entityId)`：`level->getEntity(entityId)`，
  非玩家时 `LOGE` 后返回 NULL。Rust Level 按类型分列表存放（`entities: Vec<Player>`），
  只在玩家列表查找（日志省略，行为 None 等价）。
- `:44-48` `findPlayer(level, source)`：遍历 `level->players` 比较 `owner == *source`。
- `:50-57` `findPlayer(level, entityId, source)`：`entityId != -1` 且找到就返回；
  否则 `source != NULL` 按 source 找。
- `:59-67` `handle(level, source, RespawnPacket*)`：`findPlayer(level, packet->entityId, NULL)`；
  找到就 `p->moveTo(x, y, z, p->yRot, p->xRot); p->reset(); p->resetPos(true);`。
- `Entity.cpp:93-106` `resetPos(bool clearMore)`：`if (level == NULL) return;`
  `while (y > 0) { setPos(x, y, z); if (level->getCubes(this, bb).size() == 0) break; y += 1; }`
  `xd = yd = zd = 0; xRot = 0;`。
- `Player.cpp:388-404` `Player::resetPos(bool clearMore)`：
  `if (!isSleeping()) { heightOffset = 1.62f; setSize(0.6f, 1.8f); super::resetPos(clearMore); }`
  `invisible = false;` `if (clearMore) { health = getMaxHealth(); deathTime = 0; playerIsSleeping = false; }`。
- `Player.h:179` `RakNet::RakNetGUID owner`；`RakNetGUID` 仅 `g: u64` 参与线上/比较。
- `MoveEntityPacket.h:20-23`：`MoveEntityPacket_PosRot` 不覆写 `handle`，继承基类
  `callback->handle(source, (MoveEntityPacket*)this)`。

## 4. 映射设计

- `mc-net::net_event_callback`（新模块）：
  - `pub trait NetEventCallback`：5 个生命周期默认方法 + 48 个 `handle_<snake>` 默认方法；
  - `find_player_by_entity_id` / `find_player_by_source` / `find_player(3 参)`；
  - `handle_respawn_common(level, source, packet)`（公共 3 参重载）。
- `mc-net::packet::registry`：`Packet::handle(&self, source: u64, callback: &mut dyn NetEventCallback)`；
  `MoveEntityPosRot` 转成基类 `MoveEntityPacket`（含 `has_rot=true`）分发。
- `mc-world::entity`：`Entity::reset_pos<L: CollisionLevel>(&mut self, level, clear_more)`。
- `mc-world::entity::mob::player`：`Player.owner: u64`（默认 0）、`is_sleeping()`、
  `reset_pos<L: CollisionLevel>(&mut self, level, clear_more)`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 48 个 handle 方法 + 生命周期默认空实现的接口
- [x] `Packet::handle` 枚举分发（含 PosRot → 基类 handler）
- [x] findPlayer 三形态与优先级
- [x] 公共重生的 moveTo/reset/resetPos(true) 效果
- [x] Entity/Player reset_pos 与 owner/is_sleeping
- [x] fmt / clippy / test 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 重载 `handle` | C++ 按包类型重载 | Rust trait 唯一方法 `handle_<packet>` | Rust 无重载 |
| GUID | `RakNet::RakNetGUID` 结构 | `u64`（`g`）；`systemIndex` 不入线/不比较 | 传输与比较只用 `g` |
| `getEntity` 非玩家日志 | `LOGE` 到日志 | 省略日志，返回 None | 仅日志差异 |
| 公共重生需取出玩家 | C++ 裸指针 | 克隆玩家 → 修改 → 写回（`Level.entities[idx]`） | 借用检查等价语义 |
| `Entity::resetPos` 的 `level == NULL` 分支 | 直接返回 | Rust 必传 `&L` | 类型系统保证 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-net --lib` **19/19**（新增 net_event_callback 4：find_player/公共重生×2/分发） |
| 回归 | `cargo test -p mc-world`（含 lib）全绿；7 个既有 golden 测试全绿 |
| 后续 | PORT-NET-009 `ClientSideNetworkHandler`；PORT-NET-010 `ServerSideNetworkHandler` |
