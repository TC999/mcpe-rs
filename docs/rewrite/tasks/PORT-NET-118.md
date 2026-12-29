---
id: PORT-NET-118
title: "ADR-002 阶段 4c 后续-1：客户端世界 tick（MultiPlayerLevel::tick + 客户端 Level::tickEntities + 计划刻/tickTiles 覆写）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-client/src/multiplayer.rs
  - crates/mc-client/tests/multiplayer_loopback.rs
  - docs/rewrite/tasks/PORT-NET-118.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-117]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-117 §0「不在本卡」第 1 项）

客户端联机 Level 的世界 tick：源 `Minecraft::tick` 的 `level->tickEntities(); level->tick();`（Minecraft.cpp:563-565）
+ `MultiPlayerLevel::tick`（MultiPlayerLevel.h:51-77）+ `MultiPlayerLevel` 对 `addToTickNextTick`/`tickPendingTicks`/`tickTiles` 的覆写
（MultiPlayerLevel.h:93-98、:201-202）。本卡只做世界 tick；`updatesToReset` 重置逻辑留 PORT-NET-119。

## 1. 目标

1. `Level` 增加 `multiplayer_client: bool`（默认 false；源 `MultiPlayerLevel` 子类的等价标记），会话 `handle_start_game` 创建客户端 Level 时置 true；
2. `Level::tick` 在该标记下执行源 `MultiPlayerLevel::tick` 的已移植段：`adventureSettings.doTickTime` → `time += 1`；`updateSkyDarken()`；
   不执行 `tickPendingTicks`/`tickTiles`/`updateLights`（源覆写为空 / 无该调用）；
3. `Level::add_to_tick_next_tick` / `tick_pending_ticks` / `tick_tiles` 在该标记下按源覆写 no-op（空 / false / 空）；
4. `MultiplayerSession::tick_level()`：`level.tick_entities(random, ClientSideMobLevel)` → `level.tick()` → `while level.update_lights() {}`
   （源 `Minecraft::tick` + `Minecraft::update` 的 `level->updateLights()`；帧/刻合一的 headless 差异见 §4）；
5. 真实 UDP loopback 测试：客户端联机 Level 的世界 tick（时间/skyDarken/实体 baseTick/计划刻 no-op）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 时间推进 | 客户端 Level（`multiplayer_client=true`，`do_tick_time=true`）→ `tick_level` | `level.time == 旧值 + 1`（`TIME_STEP`） | L1 |
| 2 | skyDarken | 同上 | `level.sky_darken == level.get_sky_darken(1.0)` | L1 |
| 3 | 实体 tick | 同上（StartGame 已创建本地玩家） | `player.mob.entity.tick_count` 增加（`tick_entities` → `base_tick`） | L1 |
| 4 | doTickTime=false | 置 `adventure_settings.do_tick_time=false` → `tick_level` | `level.time` 不变 | L1 |
| 5 | 计划刻 | `add_to_tick_next_tick(3,20,5,1,0)` | `tick_next_tick_set` 仍为空（源覆写空）；`tick_pending_ticks(true)==false`；`tick_tiles()` 为空 | L1 |
| 6 | 单机/服务端不受影响 | `multiplayer_client=false` 的 `Level` | `tick` 仍走 `Level::tick` 原路径（既有 golden 不变） | L1 |

## 3. 源行为笔记

- `Minecraft::tick`（Minecraft.cpp:550-565）：`level->tickEntities(); level->tick();`（玩家输入、gameMode 之前/之后的顺序见 PORT-WORLD-044 既有实现）；
- `Minecraft::update`（:469-470）：`if (level && !isGeneratingLevel) level->updateLights();`；
- `MultiPlayerLevel::tick`（MultiPlayerLevel.h:51-77）：`if (adventureSettings.doTickTime) setTime(getTime()+1); updateSkyDarken();` + reEntries（最多 10 个）+ `updatesToReset` 倒计时重置（后两者本卡不含）；
- `MultiPlayerLevel::addToTickNextTick`（:93-94）空；`tickPendingTicks`（:96-98）返回 false；`tickTiles`（:201-202）空；
- 源 `Level::tick`（Level.cpp:184-232）为服务端/单机路径：`tickPendingTicks` + `tickTiles` + 光照；`Minecraft::update` 另调 `updateLights`。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：新增字段 `pub multiplayer_client: bool`（`Level::new` 默认 false）；
  `Level::tick` 开头分支：`if multiplayer_client { if do_tick_time { time += TIME_STEP; } update_sky_darken(); return; }`；
  `add_to_tick_next_tick` / `tick_pending_ticks` / `tick_tiles` 开头 `if multiplayer_client { return ... }`；
- `crates/mc-client/src/multiplayer.rs`：`handle_start_game` 在新建 Level 时置 `multiplayer_client = true`；新增 `pub fn tick_level(&mut self)`：
  取会话 Level → `level.tick_entities(&mut event_random, &mut ClientSideMobLevel)` → `level.tick()` → `while level.update_lights() {}`；无 Level 时 no-op；
- 测试：`mc-client/tests/multiplayer_loopback.rs` 新增 1 项（§2 #1-#5）；既有 golden 全绿验证 `multiplayer_client=false` 无回归；
- 差异登记：
  1. 源 `MultiPlayerLevel::tick` 的 `reEntries`（`putEntity` 相关，最多 10/tick）未实现（PORT-NET-119 的本地预测/实体表一并评估）；
  2. 源 `MultiPlayerLevel::tick` 的 `updatesToReset` 重置未实现（PORT-NET-119）；
  3. 源 `MultiPlayerLevel::validateSpawn` 已由会话在 StartGame 处理中直接 `set_spawn_pos(8,64,8)`（PORT-NET-117 §4 差异 4），本卡不改；
  4. `Minecraft::update` 的 `updateLights` 每帧调用 vs `tick_level` 每 20Hz 合并调用（headless 无帧循环；差异）；
  5. 源客户端 `tickEntities` 在 `level` 上执行；Rust `Level::tick_entities` 分表顺序（players → item_entities → mobs → primed_tnts → TE）沿用既有差异；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level::multiplayer_client` 标记 + `tick`/计划刻/tickTiles 覆写与源 `MultiPlayerLevel` 等价（单机/服务端默认 false 不变）；
- [x] `MultiplayerSession::tick_level` 执行 `tickEntities` + 客户端 `tick`（不含服务端路径）；
- [x] `multiplayer_loopback` 新用例通过；`cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-world -p mc-net -p mc-server -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-1：客户端世界 tick（MultiPlayerLevel::tick + 客户端 tickEntities） |
| 实现 | `mc-world::Level`：`multiplayer_client` 字段 + `tick` 客户端分支 + `add_to_tick_next_tick`/`tick_pending_ticks`/`tick_tiles` 覆写；`mc-client::MultiplayerSession::tick_level`；`handle_start_game` 置标记 |
| 测试 | `mc-client` 集成 `multiplayer_loopback` **10/10**（+1 `client_world_tick_advances_time_and_sky_darken_only`）；全仓相关测试全绿；golden 不变 |
| 后续 | PORT-NET-119：本地预测/updatesToReset + MultiPlayerLevel 实体表覆写 |
