---
id: PORT-NET-070
title: "阶段 3 接线：客户端 EntityEvent 处理 + Mob/Player handleEntityEvent 子集（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-world/src/entity/kinds.rs
  - crates/mc-world/src/entity/player.rs
  - crates/mc-world/tests/golden_mob.rs
  - crates/mc-world/tests/golden_player.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-009, PORT-WORLD-033, PORT-WORLD-034, PORT-WORLD-036, PORT-WORLD-039, PORT-NET-069]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：`ClientSideNetworkHandler::handle(EntityEventPacket*)`（ClientSideNetworkHandler.cpp:452-457）：

- `if (!level) return;`；
- `Entity* e = level->getEntity(packet->entityId);`；
- `if (e) e->handleEntityEvent(packet->eventId);`（虚分派）。

虚分派子集：
- `Mob::handleEntityEvent(char id)`（Mob.cpp:988-1005）：`HURT` 重置动画字段 + 播放受伤音 + `hurt(NULL, 0)`；`DEATH` 播放死亡音 + `health = 0` + `die(NULL)`；其它 → `Entity::handleEntityEvent`（Entity.h:101 空）；
- `Player::handleEntityEvent(char id)`（Player.cpp:825-831）：`USE_ITEM_COMPLETE` → `completeUsingItem()`；其它 → `Mob::handleEntityEvent`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 事件常量 | 源 EntityEvent.h:8-20 | HURT=2、DEATH=3、USE_ITEM_COMPLETE=9（**勘误**：PORT-WORLD-033 误植 HURT=32） | L0 |
| 音效选择 | 僵尸/未登记类型 | `hurt_sound = KindBehavior.hurt_sound`（僵尸 `mob.zombiehurt`），未登记类型/基类 `random.hurt`；`death_sound` 同理 | L1 |
| level 缺失 | `handle_entity_event(None, pkt, rng)` | 无动作（源 :453） | L1 |
| 实体未命中 | entity_id 不存在 | 无动作（源 :455-456） | L1 |
| 命中 Player：HURT | 客户端 level 的玩家 | `walk_anim_speed=1.5`、`invulnerable_time=invulnerable_duration`、`hurt_time=hurt_duration=10`、`hurt_dir=0`；播 `getHurtSound`；`hurt(NULL,0)` 客户端直接返回 → `health` 不变、无广播（Mob.cpp:393） | L1 |
| 命中 Player：DEATH | 客户端 level 的玩家 | 播 `getDeathSound`；`health=0`；`die(NULL)` 客户端无掉落/无广播 | L1 |
| 命中 Mob：HURT/DEATH | 客户端 level 的 Mob | 同 Player（经 `Mob::handle_entity_event`） | L1 |
| 命中 Mob：其它事件（如 1） | JUMP | 无动作（Entity 基类空） | L1 |
| Player：USE_ITEM_COMPLETE | `use_item` 为空（当前恒空） | `completeUsingItem` 的 `!useItem.isNull()` 为假 → 无动作；不进入 Mob 分支 | L1 |
| 服务端 Mob::handle_entity_event HURT | 非客户端 MobLevel（`is_client_side=false`） | `invulnerable_time` 已由事件置满且 `dmg(0) <= last_hurt(0)` → `hurt(NULL,0)` 在 Mob.cpp:400-401 早退：health 不变、无广播、仅 `getHurtSound` 一次 | L1 |
| 命中 ItemEntity | item entity id | `Entity::handleEntityEvent` 基类空 → 无动作 | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_entity_event` | 调 handler（level/random 注入） | L1 |
| 端到端 | 登录后 server 单播 EntityEvent(50, HURT) | client 玩家 `walk_anim_speed=1.5`、`hurt_time=10` | L1 |

## 3. 源行为笔记

- `Mob::handleEntityEvent(char id)`（Mob.cpp:988-1005）：HURT → `walkAnimSpeed=1.5; invulnerableTime=invulnerableDuration; hurtTime=hurtDuration=10; hurtDir=0; level->playSound(this, getHurtSound(), getSoundVolume(), getVoicePitch()); hurt(NULL, 0);`；DEATH → `level->playSound(this, getDeathSound(), ...); health=0; die(NULL);`；else → `super::handleEntityEvent(id)`（Entity.h:101 空）。
- `Mob::hurt(Entity*, int)`（Mob.cpp:391-441）首行 `if (level->isClientSide) return false;`：客户端 `hurt(NULL,0)` 直接返回；服务端因事件已把 `invulnerableTime = invulnerableDuration` 且 `dmg(0) <= lastHurt(0)`，在 `:400-401` 早退（无广播、无 `random.hurt`）。
- `Mob::die(Entity*)`（Mob.cpp:487-497）：仅 `!level->isClientSide` 时掉落并广播 DEATH；客户端仅 `die` 的空操作。
- `Mob::getHurtSound()/getDeathSound()/getSoundVolume()/getVoicePitch()`（Mob.cpp:451-469、128-133；子类覆写见 KindBehavior 数据）。
- `Player::handleEntityEvent(char id)`（Player.cpp:825-831）：`USE_ITEM_COMPLETE` → `completeUsingItem()`；else → `Mob::handleEntityEvent`。
- `Player::completeUsingItem()`（Player.cpp:319-351）：`if (!useItem.isNull()) { spawnEatParticles(&useItem, 10); ... useItem.useTimeDepleted(level, this); ... stopUsingItem(); }`。
- `EntityEvent` 常量（EntityEvent.h:8-20）：JUMP=1、HURT=2、DEATH=3、START_ATTACKING=4、STOP_ATTACKING=5、TAMING_FAILED=6、TAMING_SUCCEEDED=7、SHAKE_WETNESS=8、USE_ITEM_COMPLETE=9、EAT_GRASS=10。
- `ClientSideNetworkHandler::handle(EntityEventPacket*)`（:452-457）：level 空守卫 → `level->getEntity(entityId)` → `e->handleEntityEvent(eventId)`。

## 4. 映射设计

- `crates/mc-world/src/entity/mob.rs`：
  - `entity_event` 常量按源修正（HURT=2）并补全 JUMP/USE_ITEM_COMPLETE 等；
  - `ClientSideMobLevel`：客户端 `level->isClientSide == true` 的最小 MobLevel（is_client_side=true，其余空实现；源 playSound 的本地监听者未接线，差异登记）；
  - `Mob::hurt_sound()/death_sound()` 按 `entity_type` 查 KindBehavior（未登记/基类返回 `random.hurt`）；
  - `Mob::handle_entity_event(id, level: &mut impl MobLevel, random: &mut Random)`：HURT/DEATH 按源顺序；else 空。
- `crates/mc-world/src/entity/kinds.rs`：`behavior_for(entity_type) -> Option<&'static KindBehavior>`。
- `crates/mc-world/src/entity/player.rs`：
  - `Player::handle_entity_event(id, level, random)`：USE_ITEM_COMPLETE → complete_using_item()，否则委托 `mob.handle_entity_event`；
  - `Player::complete_using_item()`：当前仅 `use_item.is_null()` 路径（差异登记）。
- `crates/mc-net/src/client_handler.rs`：
  - `ClientSideNetworkHandler::handle_entity_event(level: Option<&mut Level>, packet, random)`：level 缺失 return；按 players → mobs 查找并调对应 `handle_entity_event`（item_entities 为 Entity 基类空操作）；
  - `ClientNetworkCallback` 增 `event_random: Random`（默认 `Random::new(0)`），实现 `NetEventCallback::handle_entity_event` 转发。
- 差异（登记）：
  1. `MobLevel::play_sound(name)` 只保留音名，源 `getSoundVolume()/getVoicePitch()`（消耗 Mob.random）与坐标未建模（既有 trait 简化，与 hurt_base 的 play_sound 一致）；客户端本地声音监听者未接线 → `ClientSideMobLevel::play_sound` 空。
  2. `completeUsingItem` 的非空 `useItem` 分支未移植（startUsingItem/useTimeDepleted/spawnEatParticles 属物品使用系统）；当前 rust `use_item` 恒空 → 与源 `!useItem.isNull()` 为假等价。
  3. Sheep::handleEntityEvent(EAT_GRASS) 子类字段（eatAnimationTick）未建模：Rust 统一 Mob → 走基类 else → 无动作。
  4. 源 `e->handleEntityEvent` 虚分派还含 Sheep 等子类；Rust 仅 Player/Mob 实现，其余实体走基类空操作。
  5. 客户端 `level->playSound` 在源会播本地声音；Rust headless 网络层未接音频后端（差异）。
  6. 服务端 `ServerSideNetworkHandler::handle(EntityEventPacket*)`（:534-539）同逻辑转发属后续卡（本卡仅客户端处理）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `entity_event` 常量与源一致（HURT=2 等）
- [x] `behavior_for` / `Mob::hurt_sound/death_sound` 覆盖僵尸与基类默认
- [x] `Mob::handle_entity_event` 覆盖 HURT（客户端与早退路径）、DEATH、其它事件
- [x] `Player::handle_entity_event` 覆盖 USE_ITEM_COMPLETE（空 use_item）与委托 Mob
- [x] `handle_entity_event` 覆盖 level 缺失 / 未命中 / Player / Mob / ItemEntity
- [x] `ClientNetworkCallback::handle_entity_event` 转发
- [x] 端到端：登录后 server 单播 EntityEvent(50, HURT) → client 玩家状态变化
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 EntityEvent 处理 + Mob/Player handleEntityEvent 子集 |
| 测试 | `mc-net --lib` **215/215**（新增 2：`handle_entity_event_dispatches_player_mob_and_ignores_item_and_unknown`、`client_network_callback_forwards_entity_event`）；`raknet_instance_handlers` **17/17**（新增 `client_entity_event_hurt_updates_player_after_login`）；`mc-world` golden_mob **20/20**（新增 6：常量、音效名、HURT 客户端/服务端早退、DEATH、其它事件空操作）；golden_player **20/20**（新增 `player_handle_entity_event_use_item_complete_and_mob_delegate`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | **勘误**：PORT-WORLD-033 将 `entity_event::HURT` 误植为 32，源 EntityEvent.h:9 为 2（本卡修正并补全常量）；`handleEntityEvent(HURT)` 先把 `invulnerableTime` 置为 `invulnerableDuration` 再 `hurt(NULL,0)`：客户端 `isClientSide` 直接返回，服务端因 `dmg(0) <= lastHurt(0)` 早退（无广播）；DEATH 客户端仅 `health=0` + 死亡音；客户端实体事件需 `ClientSideMobLevel`（is_client_side=true）承接 no-op 副作用 |
| 后续 | PORT-NET-071：服务端 RemoveBlock（ServerSideNetworkHandler.cpp:343-367）或服务端 EntityEvent（:534-539） |