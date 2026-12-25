---
id: PORT-NET-073
title: "阶段 3 接线：服务端 SetHealth 处理（owner 查找 + HEALTH_MODIFY_OFFSET 差分 hurt/heal）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-073.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-010, PORT-WORLD-033, PORT-WORLD-036, PORT-NET-071]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：`ServerSideNetworkHandler::handle(const RakNetGUID& source, SetHealthPacket* packet)`（ServerSideNetworkHandler.cpp:630-643）：

- 遍历 `level->players`：`if (p->owner == source) {`
  - `if (packet->health <= -32) { int diff = packet->health - SetHealthPacket::HEALTH_MODIFY_OFFSET;`
    - `if (diff > 0) p->hurt(NULL, diff); else if (diff < 0) p->heal(-diff);`
  - `}`
  - `break;`
- `}`

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_set_health(None, ...)` | 无动作（源未判空、NULL 为 UB；Rust 安全 no-op，差异登记） | L1 |
| source 未命中 owner | 无 owner==source 玩家 | 无动作（源循环完无命中） | L1 |
| health > -32 | -31 / 0 / 20 | `if (health <= -32)` 不成立 → 无动作 | L1 |
| health == -32 | diff = -32 - (-64) = 32 > 0 | `p->hurt(NULL, 32)`：玩家 20-32=-12；`invulnerable_time=duration`；`hurt_time=hurt_duration=10`；服务端 hurt 链广播 `EntityEvent(HURT=2)` 与 `EntityEvent(DEATH=3)`（全部客户端 send_all） | L1 |
| health = -59 | diff = 5 > 0 | `p->hurt(NULL, 5)` → health 15；广播 HURT | L1 |
| health = -64 | diff = 0 | 不 hurt 不 heal | L1 |
| health = -70 | diff = -6 < 0 | `p->heal(6)`（Mob::heal）：health += 6、clamp ≤20、`invulnerable_time = duration/2`；无广播 | L1 |
| heal 边界 | health≤0 或超过 20 | health≤0 早退；超过 20 钳制 20 | L1 |
| 适配器转发 | `ServerNetworkCallback::handle_set_health` | 转发 handler（level/sink/event_random） | L1 |
| 端到端 | 登录 + Ready 后 client 发 SetHealth(-59) → 15 + 广播 HURT；再发 SetHealth(-70) → health 20 | 服务端状态与广播吻合 | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(SetHealthPacket*)`（:630-643）：无 `if (!level) return;`，直接循环 `level->players`（NULL 为 UB）；按 `owner == source` 找到第一个玩家后 `break`；仅 `packet->health <= -32` 时按 `diff = health - HEALTH_MODIFY_OFFSET` 分派 hurt/heal。
- `SetHealthPacket`（SetHealthPacket.h:8-39）：`HEALTH_MODIFY_OFFSET = -64`；`int health` 线上按 `(signed char)` 读写（Rust 包结构 `health: i32`，write_i8/read i8）。
- 客户端发送语义：`LocalPlayer.cpp:465` `SetHealthPacket(HEALTH_MODIFY_OFFSET + dmg)`（diff=dmg>0 → hurt）；`SimpleFoodData.cpp:28` `SetHealthPacket(HEALTH_MODIFY_OFFSET - healAmount)`（diff<0 → heal）。
- `Player::hurt(Entity* source, int dmg)`（Player.cpp:665-694）：invulnerable→false；noActionTime=0；health<=0→false；`isSleeping() && !level->isClientSide` → `stopSleepInBed(true,true,false)`（未移植，差异）；`source != NULL && (BaseEnemy || Arrow)` 才做难度调整（source==NULL → 无调整）；dmg==0→false；`super::hurt(source, dmg)`。
- `Mob::hurt`（Mob.cpp:391-441）：`level->isClientSide` 早退；walkAnimSpeed=1.5；无敌帧/差值结算；`broadcastEntityEvent(HURT)`；health<=0 → `die(source)`；否则播 hurt 音。
- `Mob::heal`（Mob.cpp:383-389）：health<=0→return；health+=heal；钳 20；`invulnerableTime = invulnerableDuration/2`。
- `Level::broadcastEntityEvent`（Level.cpp:2064-2069）：`if (isClientSide) return; EntityEventPacket packet(e->entityId, eventId); raknetInstance->send(packet);`（广播）。
- `ServerMobLevel`（PORT-NET-071）：服务端 Level 侧适配（broadcast→send_all、spawn 收集后落盘、play_sound no-op、is_client_side=false）。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - 新增 `ServerSideNetworkHandler::handle_set_health(&mut self, level: Option<&mut Level>, source: u64, packet: &SetHealthPacket, sink: &mut dyn ServerPacketSink, random: &mut Random)`：
    - `level?`（安全化源 UB）；按 `entities.iter().position(|p| p.owner == source)`（等价源按 `level->players` 遍历 + 命中 break；Rust `entities` 即 players 列表）；
    - `if packet.health > -32 return;`；
    - `diff = packet.health - SetHealthPacket::HEALTH_MODIFY_OFFSET`（-64）；
    - diff > 0：构造 `ServerMobLevel`（绑定玩家 entity_id）→ 调 `Player::hurt(diff, false /* 非敌对 */, Difficulty::Normal, &mut mob_level, random)`，收集 spawns 后按玩家坐标 `level.spawn_item(...)` + `throw_time = 10`；
    - diff < 0：`level.entities[idx].mob.heal(-diff)`（Player 无覆盖，源继承 Mob::heal）；
  - `ServerNetworkCallback` 实现 `NetEventCallback::handle_set_health` 转发（`level`/`sink`/`event_random`）。
- 差异（登记）：
  1. 源未检查 `level` 为空（直接 `level->players`，NULL 为 UB）；Rust `level?` 安全 no-op。
  2. `p->hurt(NULL, diff)` 的 source==NULL → 非敌对，不进入难度调整；Rust 以 `is_hostile=false` 表达（`Difficulty` 值不参与）。
  3. `Player::hurt` 的 `isSleeping() && !isClientSide → stopSleepInBed(true,true,false)` 未移植（PORT-WORLD-036 睡眠系统差异，本卡仅登记）。
  4. hurt 链广播经 `ServerMobLevel::broadcast_entity_event` → `sink.send_all(EntityEventPacket)`（源 `Level::broadcastEntityEvent`）；`play_sound` 服务端无监听者 no-op；`spawn_at_location` 收集后落盘（当前 `death_loot()==0` 无实际掉落，PORT-WORLD-039 既有差异）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] level 缺失 / source 未命中 / health > -32 忽略
- [x] health == -32 / -59 的 hurt 路径（health 变化 + invulnerable_time + HURT 广播；致死追加 DEATH 广播）
- [x] health == -64 无动作；health < -64 的 heal 路径（clamp 20、invulnerable_time=duration/2、无广播）
- [x] heal health<=0 早退
- [x] `ServerNetworkCallback::handle_set_health` 转发
- [x] 端到端：登录 + Ready 后 client 发 SetHealth(-59) → 服务端 15 + 广播 HURT；再发 SetHealth(-70) → 20
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 SetHealth 处理 |
| 测试 | `mc-net --lib` **224/224**（新增 3：`handle_set_health_hurts_when_diff_positive_and_threshold`、`handle_set_health_heals_when_diff_negative_and_ignores_zero`、`server_network_callback_forwards_set_health`）；`raknet_instance_handlers` **20/20**（新增 `server_set_health_applies_hurt_and_heal_after_login`）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | 阈值 `health <= -32` 且 `HEALTH_MODIFY_OFFSET=-64`：diff>0 → `Player::hurt(NULL, diff)`（source NULL → 非敌对/无难度调整），diff<0 → `Mob::heal`；服务端 hurt 链经 `ServerMobLevel` 广播 `EntityEventPacket(HURT)`；致死时 `die` 追加 `EntityEventPacket(DEATH)`；heal 设 `invulnerable_time = duration/2` 且无广播。 |
| 后续 | PORT-NET-074：服务端 PlayerAction（RELEASE_USE_ITEM/STOP_SLEEPING）或 Interact 处理（待选） |