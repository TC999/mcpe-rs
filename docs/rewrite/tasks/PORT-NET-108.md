---
id: PORT-NET-108
title: "ADR-002 阶段 4b-3c-1：服务端 Level::tick 的 MobSpawner 段（spawn_enemies/spawn_friendlies + 每 2 tick 调度 + tick_mob_spawner 接入 ServerLevel::tick）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-net/src/server_level.rs
  - crates/mc-server/tests/net_server_loopback.rs
  - docs/rewrite/tasks/PORT-NET-108.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-107, PORT-WORLD-046]
equivalence: L1
estimate: 0.5d
---

## 0. ADR-002 阶段 4b-3c 拆分（本卡裁定）

阶段 4b-3c 原定义为「mob spawner / tickTiles / ChunkSource::tick」，拆为：

| 子阶段 | 范围 | 卡 |
|---|---|---|
| 4b-3c-1 | `Level::tick` 的 MobSpawner 段（`_spawnEnemies/_spawnFriendlies` + 每 2 tick 调度 + `tick_mob_spawner` 接入 `ServerLevel::tick`） | PORT-NET-108（本卡） |
| 4b-3c-2 | `tickTiles`（玩家周边 9×9 区块 × 20 随机方块刻 + `_randValue/_addend` + `Tile::shouldTick` + `Tile::tick` 子集） | 待开卡 |
| 4b-3c-3 | `_chunkSource->tick()`（懒加载/生成队列）、tileEntities tick、`tickEntities` 的 pendingRemoved/entityIdLookup 清理 | 待开卡 |

## 1. 目标

移植源 `Level::tick` 开头的 MobSpawner 段并接入主循环：

```cpp
if (!isClientSide && levelData.getSpawnMobs()) {
    static int _mobSpawnTick = 0;
    const int MobSpawnInterval = 2;
    if (++_mobSpawnTick >= MobSpawnInterval) {
        _mobSpawnTick = 0;
        MobSpawner::tick(this, _spawnEnemies && difficulty > Difficulty::PEACEFUL,
                        _spawnFriendlies && (levelData.getTime() % 400) < MobSpawnInterval);
    }
}
```

源路径：
- `cpp/handheld/src/world/level/Level.cpp:184-195`（MobSpawner 段）；
- `cpp/handheld/src/world/level/Level.cpp:47-48`（`_spawnFriendlies(true)`、`_spawnEnemies(true)`）；
- `cpp/handheld/src/world/level/Level.h:246`（`setSpawnSettings(bool, bool)`）、`:320-321`（字段）；
- `cpp/handheld/src/world/level/MobSpawner.cpp`（运行时刷怪：Rust 已有简化移植 `mc_world::mob_spawner::tick_spawner`，本卡只接调用）；
- `cpp/handheld/src/world/level/Level.cpp:339-358`（`tickPendingTicks`：Rust `Level::tick` 已调用）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 调度间隔 | 连续 `tick_mob_spawner` | 第 1 次 `mob_spawn_tick=1` 不调用；第 2 次归 0 并调用 `tick_spawner`；循环 | L1 |
| 客户端/禁刷 | `is_client_side=true` 或 `spawn_mobs=false` | 不计数、不调用 | L1 |
| 敌人条件 | `spawn_enemies && !difficulty_peaceful` | 作为 `spawn_enemies` 传入 `tick_spawner`（简化实现只支持敌人；其余 → 不刷） | L1 |
| 友好条件 | `spawn_friendlies && (time % 400) < 2` | 作为 friendlies 参数传入（Rust `tick_spawner` 的 `spawn_mut` 参数当前忽略，差异登记） | L1 |
| 默认值 | `Level::new()` | `spawn_enemies=true`、`spawn_friendlies=true`、`mob_spawn_tick=0` | L1 |
| `set_spawn_settings` | `(false, true)` | 只改标志；之后敌人条件不成立 | L1 |
| ServerLevel::tick 顺序 | 每 tick | `level.tick_mob_spawner()` 在 `level.tick()` 之前（源 `Level::tick` 开头，且 time 尚未 +1） | L1 |
| 端到端 | `NetServer::tick` 若干次 | `level.mob_spawn_tick` 在 0/1 间交替（每 2 tick 触发一次） | L1 |

## 3. 源行为笔记

- 源 `Level::Level` 构造：`_spawnFriendlies(true)`、`_spawnEnemies(true)`（Level.cpp:47-48）；`_randValue(42184323)`、`_addend(1013904223)`（:42-43，tickTiles 用，4b-3c-2）；
- 源 `Level::tick` 第一段（:185-195）：仅在非客户端且 `levelData.getSpawnMobs()` 时；`_mobSpawnTick` 为函数内 `static`（跨 Level 实例共享）；每 2 tick 调 `MobSpawner::tick(this, spawnEnemies && difficulty > PEACEFUL, spawnFriendlies && (time % 400) < 2)`；
- `Level::setSpawnSettings(bool spawnEnemies, bool spawnFriendlies)`（Level.h:246；实现见 Level.cpp，直接赋值字段）；
- `MobSpawner::tick(Level*, bool spawnEnemies, bool spawnFriendlies)`：Rust `tick_spawner(&mut Level, spawn_enemies, spawn_mut, &mut Random)` 是既有简化移植（省略 cluster/动物同类型上限/静态缓存；`spawn_mut` 忽略）。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：
  - 字段 `pub spawn_enemies: bool`（默认 true）、`pub spawn_friendlies: bool`（默认 true）、`pub mob_spawn_tick: i32`（默认 0）；
  - `pub fn set_spawn_settings(&mut self, spawn_enemies: bool, spawn_friendlies: bool)`（源 `Level::setSpawnSettings`）；
  - `pub fn tick_mob_spawner(&mut self)`：`!is_client_side && spawn_mobs` → `mob_spawn_tick += 1`；`>= 2` → 归 0 并 `let mut random = mem::replace(&mut self.random, Random::new(0)); mob_spawner::tick_spawner(self, self.spawn_enemies && !self.difficulty_peaceful, self.spawn_friendlies && (self.time % 400) < 2, &mut random); self.random = random;`；
- `crates/mc-net/src/server_level.rs`：`ServerLevel::tick` 在 `level.tick()` 之前调用 `level.tick_mob_spawner()`；
- 测试：`mc-world` `golden_level` +1（调度/条件/默认值/`set_spawn_settings`）；`mc-server` 集成 +1（`NetServer::tick` 的 0/1 交替）。

差异登记：
1. 源 `_mobSpawnTick` 是函数内 `static`（跨 Level 实例全局共享）；Rust 以 `Level.mob_spawn_tick` 字段承载（headless 单 Level 等价；多 Level/并行测试互不影响，差异登记）；
2. 源 `MobSpawner::tick` 的完整 cluster/动物/静态缓存逻辑未移植（既有差异，Rust 简化版 `tick_spawner` 只刷敌人、`spawn_mut` 忽略）；
3. 源 `difficulty > Difficulty::PEACEFUL`：Rust `Level` 以 `difficulty_peaceful: bool` 表达（既有模型），条件 `!difficulty_peaceful` 等价于「非 PEACEFUL」；
4. 源 `levelData.getTime()` 用 `long`（i64）；Rust `Level.time: i64`，`time % 400 < 2` 直接等价；
5. 源 `MobSpawner::tick` 内 `level->addEntity(mob)` → `entityAdded` → `AddMobPacket` 广播：Rust 既有差异（`tick_spawner` 直接推入 `level.mobs`，无广播）——本卡只接调用，不新增差异；
6. `tickTiles` / `ChunkSource::tick` / tileEntities tick 留 4b-3c-2/3。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level` 新增 `spawn_enemies`/`spawn_friendlies`/`mob_spawn_tick` 与 `set_spawn_settings`/`tick_mob_spawner`，与源等价；
- [x] `ServerLevel::tick` 在 `level.tick()` 之前调用 `tick_mob_spawner`；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-1：MobSpawner 段接入 |
| 新字段/方法 | `Level::{spawn_enemies, spawn_friendlies, mob_spawn_tick}`（默认 true/true/0）+ `set_spawn_settings` + `tick_mob_spawner`（源 Level.cpp:184-195）；`ServerLevel::tick` 在 `level.tick()` 前调用 `tick_mob_spawner` |
| 行为 | `!is_client_side && spawn_mobs` → `++mob_spawn_tick >= 2` → 归 0 并 `tick_spawner(spawn_enemies && !difficulty_peaceful, spawn_friendlies && (time % 400) < 2, level.random)` |
| 测试 | `mc-world` `golden_level` **30/30**（+1 `mob_spawner_tick_schedule_and_conditions`：每 2 tick 调度 / 客户端与 spawn_mobs 守卫 / `spawn_enemies=false` 不消耗随机 / `true` 进入刷怪循环 / `set_spawn_settings`）；`mc-server` `net_server_loopback` **12/12**（+1 `server_level_runs_mob_spawner_every_two_ticks`）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) 源 `_mobSpawnTick` 是函数内 `static`（跨 Level 共享）→ Rust `Level.mob_spawn_tick` 字段（差异登记）；(2) MobSpawner 段在 `Level::tick` 开头（time 尚未 +1）→ `ServerLevel::tick` 在 `level.tick()` 前调用；(3) `spawn_enemies=false` 时 `tick_spawner` 立即返回、不消耗 `level.random`（测试以随机序列区分是否进入刷怪循环）；(4) `tick_spawner` 的 `spawn_mut`（friendlies）当前忽略（既有简化差异）；(5) tickTiles/ChunkSource/tileEntities 留 4b-3c-2/3 |
| 后续 | PORT-NET-109：阶段 4b-3c-2 tickTiles（9×9×20 + `_randValue`/`_addend` + `Tile::shouldTick`/`Tile::tick` 子集）；PORT-NET-110：阶段 4b-3c-3 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

