---
id: PORT-NET-089
title: "阶段 3 差异收敛：服务端 Level::explode 接线（mc-world 世界侧包装 + mc-net ExplodePacket 广播）+ MobLevel 广播携带 entity_id"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-world/tests/golden_explosion.rs
  - crates/mc-world/tests/golden_kinds.rs
  - crates/mc-world/tests/golden_mob.rs
  - crates/mc-world/tests/golden_mob_travel.rs
  - crates/mc-world/tests/golden_player.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-089.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-088, PORT-NET-071, PORT-NET-079]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-088 登记的差异：「`Level::explode(Entity* source, x, y, z, r, fire)` 包装（Explosion → explode →
finalize → `ExplodePacket` 广播）未移植；`e->hurt` 的 HURT/DEATH 广播经单一 `ServerMobLevel` 固定 entity_id，
多实体爆炸场景下 entity_id 无法区分」。

源路径：
- `Level::explode(Entity* source, float x, float y, float z, float r)`（Level.cpp:1658-1660）；
- `Level::explode(Entity*, x, y, z, r, bool fire)`（Level.cpp:1663-1672）；
- `Level::broadcastEntityEvent(Entity* e, char event)`（Level.cpp:2064-2069）→ `ServerSideNetworkHandler::entityEvent`；
- `Mob::hurt` HURT 广播（Mob.cpp:431）/ `Mob::die` DEATH 广播（Mob.cpp:496）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `Level::explode` 服务端 | 非客户端 level、石层、`fire=false` | 返回 `Some(toBlow)`（`TilePosSet` 顺序）；`explode()` + `finalize` 执行；命中方块变 0 | L1 |
| `Level::explode` 客户端 | `is_client_side=true` | 返回 `None`，方块不变 | L1 |
| `ServerSideNetworkHandler::explode` 广播 | 非客户端 level + sink | `send_all(Packet::Explode(ExplodePacket{x,y,z,r,to_blow}))`，`to_blow` 与 explosion 的 `toBlow` 集合一致 | L1 |
| 实体 HURT 广播 entityId | 僵尸 entity_id=201 位于爆炸范围内的 `(3.5,64,0.5)` | 广播 `EntityEventPacket{entity_id: 201, event_id: HURT(2)}` | L1 |
| level 缺失 | `explode(None, ...)` | 无广播 | L1 |
| 客户端侧 | `is_client_side=true` 的 level | 无广播 | L1 |
| 端到端 | 登录后 server `ServerSideNetworkHandler::explode` → `ExplodePacket` 广播 → client | client 清除对应方块，客户端不落物；与服务端 finalize 结果一致 | L1 |
| MobLevel 广播签名 | `Mob::hurt_base` / `Mob::die` | 传入 `self.entity.entity_id`；NoMobLevel/ClientSideMobLevel/测试实现兼容 | L1 |

## 3. 源行为笔记

- `Level::explode(source, x, y, z, r)`（Level.cpp:1658-1660）→ 转调 `explode(source, x, y, z, r, false)`；
- `Level::explode(source, x, y, z, r, fire)`（Level.cpp:1663-1672）：`if (!isClientSide) { Explosion explosion(this, source, x, y, z, r); explosion.fire = fire; explosion.explode(); explosion.finalizeExplosion(); ExplodePacket packet(x, y, z, r, explosion.toBlow); raknetInstance->send(packet); }`；
- `ExplodePacket` 构造（ExplodePacket.h:21-27）：`toBlow(tiles.begin(), tiles.end())`（TilePosSet 顺序 = hashCode 升序）；
- `Level::broadcastEntityEvent(Entity* e, char event)`（Level.cpp:2064-2069）→ 各 listener 的 `entityEvent(e, event)` → `EntityEventPacket(e->entityId, event)`；
- `Mob::hurt`（Mob.cpp:431）`level->broadcastEntityEvent(this, EntityEvent::HURT)`；`Mob::die`（:496）`level->broadcastEntityEvent(this, EntityEvent::DEATH)`。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：新增 `Level::explode(&mut self, source: Option<ExplosionSource>, x, y, z, r, fire: bool, mob_level: &mut impl MobLevel, random: &mut Random) -> Option<Vec<Pos>>`：
  - `is_client_side` → `None`（源 `!isClientSide` 守卫）；
  - `Explosion::new` → `fire` / `source` → `explode(self, mob_level, random)` → `finalize_explosion(self)`；
  - 返回 `to_blow.values()`（`TilePosSet` 顺序），供 mc-net 构造 `ExplodePacket`。
- `crates/mc-net/src/server_handler.rs`：
  - 新增 `ServerSideNetworkHandler::explode(&self, level: Option<&mut Level>, source: Option<ExplosionSource>, x, y, z, r, fire, sink, random)`：无 level → return；调 `level.explode(...)`（客户端侧返回 None → 不广播）；映射 `ExplodePacket { x, y, z, r, to_blow }` 后 `sink.send_all(Packet::Explode)`；
  - `MobLevel::broadcast_entity_event(&mut self, entity_id: i32, event: i32)`：`ServerMobLevel` 去掉固定 `entity_id` 字段（`new(sink)`）；广播用传入 `entity_id`；
  - 既有 `ServerMobLevel::new(sink, eid)` 调用点全部改为 `new(sink)`（`handle_interact` / `handle_set_health` / `handle_entity_event`）。
- `crates/mc-world/src/entity/mob.rs`：
  - `MobLevel::broadcast_entity_event(&mut self, entity_id: i32, event: i32)`（源 `broadcastEntityEvent(Entity*, event)`）；
  - `Mob::hurt_base` / `Mob::die` 传 `self.entity.entity_id`；`NoMobLevel` / `ClientSideMobLevel` 增加 `_entity_id`。
- 测试实现同步：`golden_kinds.rs` / `golden_mob.rs` / `golden_mob_travel.rs` / `golden_player.rs` 的 `MobLevel` 实现签名更新（事件记录语义不变）。
- 差异登记：
  1. 源 `Level::explode` 在方法内 `raknetInstance->send(packet)`；Rust 世界层无网络出口 → 拆为 mc-world `Level::explode`（返回 toBlow）+ mc-net `ServerSideNetworkHandler::explode`（广播）；
  2. 源 `Entity* source` → `Option<ExplosionSource>`（PORT-NET-088）；`Mth::random()` 与 `MobLevel` 副作用经参数注入；
  3. 源 `spawnAtLocation` 由 `ServerMobLevel::spawn_at_location` 记录后由 handler 按实体坐标落盘；爆炸期间多实体死亡时该适配器无坐标信息 → 收集后忽略；当前 `Mob::death_loot()` 恒 0，实际无掉落（PORT-WORLD-039 既有差异）；
  4. `play_sound` 服务端无监听者 no-op（既有）；
  5. 调用方 `PrimedTnt` / `Creeper` / `BedTile` 仍未移植 → `Level::explode` / `ServerSideNetworkHandler::explode` 暂无生产调用方（测试直接调用）；
  6. `Level::explode` 5 参重载映射为 `fire=false` 的调用方写法（单函数 `fire: bool` 覆盖两重载）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level::explode` 服务端返回 toBlow 并执行 explode + finalize；客户端返回 None 且不改世界
- [x] `ServerSideNetworkHandler::explode` 广播 ExplodePacket；level 缺失/客户端侧不广播
- [x] 爆炸 HURT 广播使用被击实体自身 entity_id（多实体可区分）
- [x] mob/level 测试实现全部适配新 MobLevel 签名且行为不变
- [x] 端到端：server explode → client 按 ExplodePacket 清除方块
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：服务端 `Level::explode` 包装 + `ExplodePacket` 广播 + `MobLevel` 广播携带 entity_id |
| 测试 | `golden_explosion` **11/11**（新增 `level_explode_returns_to_blow_on_server_and_none_on_client`）；`mc-net --lib` **264/264**（新增 `explode_broadcasts_explode_packet_and_entity_events_with_ids`）；`raknet_instance_handlers` **34/34**（新增 `server_explode_broadcast_clears_client_blocks_after_login`）；`golden_level` **29/29**；`golden_player` **26/26**；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源 `Level::explode` 的世界逻辑与网络发送耦合在同一方法；Rust 拆分后 `Level::explode` 返回 `TilePosSet` 顺序的 `to_blow`（BTreeMap 按 hashCode 升序），mc-net 直接映射成 `ExplodePacket`；(2) 既有 `MobLevel::broadcast_entity_event(event)` 依赖适配器构造时绑定的单 entity_id，爆炸一帧可伤害多个实体 → 改为广播时传入 `entity_id`（`Mob::hurt_base`/`Mob::die` 传 `self.entity.entity_id`），`ServerMobLevel` 去掉固定 id；(3) 客户端侧 `is_client_side` 返回 None → 不广播不落盘；`ExplodePacket` 被客户端 `handle_explode` → `finalize_explosion` 清块。 |
| 后续 | PORT-NET-090：继续差异收敛（ContainerMenu/GUI、Painting/FallingTile/Arrow/TNT/Egg/Snowball、StartGame 平台层、HeavyTile/StoneSlab/流体 onPlace、PrimedTnt/Creeper/BedTile 调用方）或 ADR-002 阶段 4 |