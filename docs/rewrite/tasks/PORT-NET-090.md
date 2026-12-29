---
id: PORT-NET-090
title: "阶段 3 差异收敛：Mob 死亡掉落接线（death_loot / DropPattern / Mob::random / Zombie::die 羽毛）+ MobLevel::spawn_at_location 携带实体坐标（爆炸掉落落盘）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-world/src/entity/kinds.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-world/tests/golden_kinds.rs
  - crates/mc-world/tests/golden_mob.rs
  - crates/mc-world/tests/golden_mob_travel.rs
  - crates/mc-world/tests/golden_player.rs
  - docs/rewrite/tasks/PORT-NET-090.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-089, PORT-NET-088, PORT-NET-071, PORT-WORLD-039]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-071 / 073 / 088 / 089 登记的差异：「`Mob::death_loot()` 恒 0（PORT-WORLD-039 子类数据未接线到 die）；
`Mob::drop_death_loot` 用 `Random::new(0)` 占位而非源 `Mob::random`；`MobLevel::spawn_at_location` 无实体坐标，
爆炸多实体死亡掉落无法落盘（PORT-NET-089 差异 3）；`Zombie::die` 羽毛掉落未接入 `Mob::die`」。

源路径：
- `Mob::die(Entity* source)`（Mob.cpp:487-497）；
- `Mob::dropDeathLoot()`（Mob.cpp:499-507）、`Mob::getDeathLoot()`（:509-512）；
- 子类 `dropDeathLoot` 覆写：Skeleton（:87-98）、Cow（:60-75）、Chicken（:97-108）、PigZombie（:112-118）、Sheep（:171-180）；
- `Zombie::die(Entity* source)`（Zombie.cpp:109-116）；
- `Entity::spawnAtLocation(resource, count, yOffs)`（Entity.cpp:899-917）：`new ItemEntity(level, x, y + yOffs, z, item)` + `throwTime = 10` + `level->addEntity(ie)`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `Mob::die` 基类（entity_type 0） | 致死 hurt / 直接 die | `death_loot()=0` → 无掉落；`broadcastEntityEvent(entity_id, DEATH)` | L1 |
| Pig 死亡掉落 | `KindBehavior.death_loot=319` + `DropPattern::Default` + `Mob::random` | `nextInt(3)` 个 `(319,1)`，坐标为实体 `(x,y,z)` | L1 |
| Skeleton/Cow/Chicken/PigZombie | `KindExtras.drop` 对应模式（忽略 `death_loot`） | `roll_death_loot` 结果逐字等于源覆写；使用 `self.random` | L1 |
| Zombie::die 羽毛 | `entity_type == ZOMBIE`，`random.nextInt(4)==0` | `spawnAtLocation(FEATHER_ID, nextInt(1)+1)`，坐标实体 `(x,y,z)` | L1 |
| 客户端侧 die | `is_client_side=true` | 无掉落、不广播 | L1 |
| `MobLevel::spawn_at_location` | 服务端击杀（EntityEvent DEATH / 爆炸 / interact / set_health） | 记录 `(x,y,z,item,count,aux)`；handler 以该坐标 `spawn_item` 并设 `throw_time = 10` | L1 |
| 掉落实体位置 | 实体位于 `(2.5,64.0,3.5)` | 生成 `ItemEntity` 坐标 `(2.5,64.0,3.5)`，id/count 与 `roll_death_loot` 一致 | L1 |
| 爆炸击杀掉落 | `ServerSideNetworkHandler::explode` 内实体被炸死 | 掉落按各自实体坐标落盘（修复 089 差异 3） | L1 |
| `Mob::death_loot()` | 按 entity_type 查 `KindBehavior.death_loot` | Pig=319、Skeleton=262、Spider=287、Cow=334、Zombie/Chicken/Sheep=0、None=0 | L1 |

## 3. 源行为笔记

- `Mob::die`（Mob.cpp:487-497）：`if (deathScore > 0 && source != NULL) source->awardKillScore(this, deathScore);`
  `if (!level->isClientSide) { if (!isBaby()) dropDeathLoot(); level->broadcastEntityEvent(this, EntityEvent::DEATH); }`；
- `Mob::dropDeathLoot`（:499-507）：`loot = getDeathLoot(); if (loot > 0) { count = random.nextInt(3); for count spawnAtLocation(loot, 1); }`
  —— `random` 为 `Mob::random` 成员（Mob.h:195）；
- `Zombie::die`（Zombie.cpp:109-116）：`super::die(source); if(!level->isClientSide) if(random.nextInt(4)==0) spawnAtLocation(feather, random.nextInt(1)+1);`；
- `DropPattern` 快照（PORT-WORLD-039 `kinds::roll_death_loot`）与源覆写一一对应：`Default`=基类、`None`=Zombie、
  `SkeletonArrowsBones`、`CowLeatherBeef`、`ChickenFeatherMeat`、`PigZombieGold`；
- `Entity::spawnAtLocation` 坐标使用实体自身 `x, y + yOffs, z`（yOffs 所有调用点为 0）。

## 4. 映射设计

- `crates/mc-world/src/entity/mob.rs`：
  - `MobLevel::spawn_at_location(&mut self, x: f32, y: f32, z: f32, item_id: i32, count: i32, aux: i32)`：
    源 `Entity::spawnAtLocation` 用 `this->x/y/z`，Rust 由 Mob 调用点传入实体坐标（爆炸多实体现每个实体坐标不同）；
  - `Mob::death_loot()` → `kinds::behavior_for(entity_type).death_loot`；
  - `Mob::drop_death_loot()` → `kinds::extras_for(entity_type).map(|e| e.drop).unwrap_or(DropPattern::Default)` +
    `kinds::roll_death_loot(pattern, loot, &mut self.random, &mut out)`，随后逐项 `spawn_at_location(self.entity.x, y, z, item, count, 0)`；
  - `Mob::die()` 非客户端分支：`drop_death_loot` → `broadcast_entity_event(entity_id, DEATH)` → `entity_type == ZOMBIE` 时
    `std::mem::replace` 借出 `self.random` 调 `zombie_die_feather_drop`（源 Zombie::die 覆写）；
  - `NoMobLevel` / `ClientSideMobLevel` 签名同步；
- `crates/mc-world/src/entity/kinds.rs`：
  - 新增 `pub fn extras_for(entity_type) -> Option<&'static KindExtras>`（Skeleton/Spider/PigZombie/Cow/Chicken/Sheep；Zombie/Pig 无 extras → 调用方用 Default，与源一致）；
  - `zombie_die_feather_drop` 的 `spawn_at_location` 传入 `self.entity.x/y/z`；
- `crates/mc-net/src/server_handler.rs`：
  - `ServerMobLevel.spawns: Vec<(f32, f32, f32, i32, i32, i32)>`（x,y,z,item,count,aux）；
  - `handle_interact`（Attack 命中 Player / Mob）、`handle_set_health`、`handle_entity_event`（Player / Mob）、`explode` 均按
    记录坐标 `level.spawn_item(sx, sy, sz, item, count, aux, random)` + `throw_time = 10` 落盘；
  - 移除原先按捕获实体位置 `pos` 落盘的写法（坐标与实体位置相同，改为随请求携带）；
- 测试实现同步：`golden_kinds`（含坐标，新增 3 测）/`golden_mob`（含坐标）/`golden_mob_travel`/`golden_player`。

差异登记：
1. `MobLevel::spawn_at_location` 增加 `x/y/z` 参数（源 `Entity::spawnAtLocation` 的 `this->x/y/z`）；handler 改为按请求坐标落盘（原按捕获实体位置，单实体时等价）；
2. `Mob::drop_death_loot` 改用 `self.random`（源 `Mob::random` 成员），取代 PORT-WORLD-033 的 `Random::new(0)` 占位；
3. 爆炸期间实体死亡掉落由 handler 在 `finalize_explosion` 之后统一落盘；源在 `hurt` 内即时 `addEntity` → item entity 创建顺序相对 `spawn_resources` 方块掉落靠后（entity_id 顺序差异登记）；
4. `Sheep::dropDeathLoot`（未剪毛掉 `cloth×1` 带颜色，Sheep.cpp:171-180）仍未接线：Rust 缺 `isSheared`/颜色状态且 `SHEEP_BEHAVIOR.death_loot` 为 0、`SHEEP_EXTRAS.drop=Default` → 当前无掉落的既有差异保持；
5. `Zombie::die` 覆写以 `Mob::die` 内 `entity_type == ZOMBIE` 分支实现（Rust 无 Mob 子类 `die` 虚分派）；`zombie_die_feather_drop` 保留公共辅助供测试；
6. `spawnAtLocation(resource, count, yOffs)` 的 `yOffs` 恒 0（源所有调用点均 0）；
7. `Mob::cause_fall_damage` 仍用 `Random::new(0)`（不在本卡范围，既有差异）；
8. 爆炸掉落仍在 `ExplodePacket` 广播前落盘（handler 内顺序：explode → spawns → send_all）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Mob::death_loot()`/`drop_death_loot` 按 `KindBehavior`/`KindExtras` 分发并用 `self.random`；
- [x] Pig/Skeleton/Cow/Chicken/PigZombie 的死亡掉落与 `roll_death_loot`（源模式快照）逐字一致；
- [x] Zombie::die 羽毛掉落按 `Mob::random` 概率在实体坐标生成；
- [x] 客户端 die 不掉落；
- [x] `spawn_at_location` 携带实体坐标，服务端各击杀路径（interact/set_health/entity_event/explode）按坐标落盘 `throw_time=10`；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：Mob 死亡掉落接线 + `spawn_at_location` 坐标 |
| 测试 | `golden_kinds` **31/31**（新增 `die_drops_kind_loot_matching_patterns_and_uses_mob_random`、`zombie_die_feather_uses_mob_random_and_entity_position`、`client_side_die_does_not_drop_loot`）；`golden_explosion` **11/11**；`golden_mob` **20/20**；`golden_player` **26/26**；`mc-net --lib` **265/265**（新增 `handle_entity_event_mob_death_drops_loot_at_entity_position`）；`raknet_instance_handlers` **34/34**；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) `KindBehavior.death_loot` 只对 `DropPattern::Default` 生效，子类覆写（Skeleton/Cow/Chicken/PigZombie）由 `KindExtras.drop` 驱动，需同时读两种数据；(2) `MobLevel::spawn_at_location` 仅有 `(item,count,aux)`，多实体场景（爆炸）无法归属坐标 → 增加 x/y/z 参数后 `ServerMobLevel` 按请求落盘；(3) 源死亡用 `Mob::random` 成员（非全局），现由 `self.random` 承接，使死亡掉落与后续随机序列一致；(4) `Zombie::die` 羽毛在 `super::die` 之后（广播 DEATH 之后）发生。 |
| 后续 | PORT-NET-091：继续差异收敛（ContainerMenu/GUI、未移植实体 Painting/FallingTile/Arrow/TNT/Egg/Snowball、StartGame 平台层、HeavyTile/StoneSlab/流体 onPlace、PrimedTnt/Creeper/BedTile 调用方）或 ADR-002 阶段 4 |