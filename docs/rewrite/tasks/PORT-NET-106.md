---
id: PORT-NET-106
title: "ADR-002 阶段 4b-3：服务端世界时间与睡眠 tick（ServerLevel::tick + updateSleepingPlayerList + awakenAllPlayers + Level::tick 的 SetTime 广播）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/player.rs
  - crates/mc-world/tests/golden_player.rs
  - crates/mc-net/src/server_level.rs
  - crates/mc-net/src/lib.rs
  - crates/mc-server/src/net_server.rs
  - crates/mc-server/tests/net_server_loopback.rs
  - docs/rewrite/tasks/PORT-NET-106.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-105, PORT-NET-069]
equivalence: L1
estimate: 0.5d
---

## 0. ADR-002 阶段 4b-3 拆分（本卡裁定）

阶段 4b-3 原定义为「服务端世界 tick」，拆为：

| 子阶段 | 范围 | 卡 |
|---|---|---|
| 4b-3a | 服务端世界时间与睡眠 tick（`ServerLevel::tick` / `updateSleepingPlayerList` / `awakenAllPlayers` / `Level::tick` 的每 256 tick `SetTime` 广播） | PORT-NET-106（本卡） |
| 4b-3b | 服务端实体 tick 接线（`Level::tickEntities` + `ServerMobLevel` 掉落/广播 + `sendEntityData`） | 待开卡 |
| 4b-3c | mob spawner / `tickTiles` / `ChunkSource::tick` | 待开卡 |

## 1. 目标

移植源 `ServerLevel.{h,cpp}`（16+62 行）与 `Level::tick` 的服务端时间片，接入 `NetServer` 主循环：

- `ServerLevel::tick`：`super::tick()` → 全玩家睡够时把 `level.time` 跳到当天起点（`newTime - newTime % TICKS_PER_DAY`）并广播 `SetTime`，然后 `awakenAllPlayers()`；
- `ServerLevel::updateSleepingPlayerList`：所有玩家进入睡眠时 `levelEvent(NULL, ALL_PLAYERS_SLEEPING=9800)` 广播并对每个玩家 `setAllPlayersSleeping()`；
- `ServerLevel::allPlayersSleeping` / `awakenAllPlayers`（起床 + `health = MAX_HEALTH` + 广播 `SetHealth(MAX_HEALTH)`）；
- `Level::tick`（基类）在非 `nightMode` 分支的 `(time & 255) == 0` 时广播 `SetTime`；
- `Player::isSleepingLongEnough()`。

源路径：
- `cpp/handheld/src/server/ServerLevel.cpp`（:12-29 updateSleepingPlayerList、:31-45 awakenAllPlayers、:47-56 allPlayersSleeping、:58-66 tick）；
- `cpp/handheld/src/world/level/Level.cpp:184-254`（`Level::tick`：mob spawner / chunkSource / skyDarken / time / `(time & 255)==0` SetTime / tickPendingTicks / tickTiles / sendEntityData）；
- `cpp/handheld/src/world/entity/player/Player.cpp:193-195`（`isSleepingLongEnough`）；
- `cpp/handheld/src/world/level/tile/LevelEvent.h:24`（`ALL_PLAYERS_SLEEPING = 9800`）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| isSleepingLongEnough | `is_sleeping=true, sleep_counter=100` | `true`；`99` → `false`；非睡眠 → `false` | L1 |
| updateSleepingPlayerList（全睡） | 2 个玩家均 `is_sleeping=true` | 广播 `LevelEvent(9800,0,0,0,0)`；两玩家 `all_players_sleeping=true`；`all_players_are_sleeping=true` | L1 |
| updateSleepingPlayerList（部分） | 1/2 玩家睡眠 | 无包；标志 false | L1 |
| updateSleepingPlayerList（重复） | 已全睡再调用 | 不再广播（`allPlayersWasSleeping`） | L1 |
| allPlayersSleeping | 全睡且每人 `sleep_counter>=100`、`!is_client_side` | `true`；任一 `sleep_counter<100` → `false` | L1 |
| awakenAllPlayers | 全睡 | 标志 false；睡眠玩家 `stop_sleep_in_bed(false,false,true)`（owner 收 `Animate(WAKE_UP)`）+ `health=20`、`last_health=20`；广播 `SetHealth(20)` | L1 |
| tick 跳夜 | `allPlayersSleeping` 为真 | `level.time = (t+TICKS_PER_DAY) - (t+TICKS_PER_DAY)%TICKS_PER_DAY`；广播 `SetTime`；`awakenAllPlayers` | L1 |
| tick 每 256 | `level.time=255` → `level.tick()`（+1=256） | 广播 `SetTime(256)` | L1 |
| NetServer 集成 | Ready 后玩家睡眠 + tick | 客户端依次收到 `LevelEvent(9800)`、`SetTime`、`Animate(WAKE_UP)`、`SetHealth(20)`；服务端玩家醒来且 `level.time` 为整天起点 | L1 |

## 3. 源行为笔记

- `ServerLevel::tick`：`super::tick()` → `if (allPlayersSleeping()) { long newTime = levelData.getTime() + TICKS_PER_DAY; levelData.setTime(newTime - (newTime % TICKS_PER_DAY)); SetTimePacket(time) 广播; awakenAllPlayers(); }`；
- `ServerLevel::allPlayersSleeping`：`allPlayersAreSleeping && !isClientSide` 且每个玩家 `isSleepingLongEnough()`；
- `ServerLevel::updateSleepingPlayerList`：先存旧值；`allPlayersAreSleeping = !players.empty()`；有任一玩家未睡 → false；`!old && new` → `levelEvent(NULL, ALL_PLAYERS_SLEEPING, 0,0,0,0)` + 每个玩家 `setAllPlayersSleeping()`；
- `ServerLevel::awakenAllPlayers`：`allPlayersAreSleeping=false`；对睡眠玩家 `stopSleepInBed(false,false,true)` + `health=MAX_HEALTH` + `lastHealth=MAX_HEALTH`；`SetHealthPacket(MAX_HEALTH)` 广播；
- `Level::tick`（非 nightMode）：`time+1`；`(time & 255) == 0` → `SetTimePacket(time)` 广播；
- `Player::isSleepingLongEnough`：`isSleeping() && sleepCounter >= SLEEP_DURATION(100)`。

## 4. 映射设计

- `crates/mc-world/src/entity/player.rs`：新增 `is_sleeping_long_enough()`；
- `crates/mc-net/src/server_level.rs`（新）：`ServerLevel { all_players_are_sleeping: bool }` + `new/update_sleeping_player_list/all_players_sleeping/awaken_all_players/tick`；`awaken_all_players` 对睡眠玩家优先走 `ServerPlayer::stop_sleep_in_bed`（发 WAKE_UP），无状态时回退 `Player::stop_sleep_in_bed`；
- `crates/mc-net/src/lib.rs`：`pub mod server_level;`；
- `crates/mc-server/src/net_server.rs`：字段 `server_level: ServerLevel`；`tick` 在 `tick_server_players` 之后：`update_sleeping_player_list(&mut level, &mut sink)` → `server_level.tick(&mut level, &mut server_players, &mut sink)` → `flush_outgoing`；
- 测试：`golden_player` +1（is_sleeping_long_enough）；`server_level` 单测 6 项；`mc-server` 集成 +1（睡眠→跳夜→唤醒 端到端）。

差异登记：
1. 源 `updateSleepingPlayerList` 在玩家上床/起床时调用（`Player::startSleepInBed`/`stopSleepInBed`）；Rust 入睡路径（`startSleepInBed`/BedTile::use 睡眠分支）未移植，本卡在 `NetServer::tick` 每 tick 调用（状态变化后 ≤1 tick 收敛），起床 handler 的 `updateLevelList` 参数仍不回调；
2. `Level::tick` 的 mob spawner、`tickTiles`、`sendEntityData`、`_chunkSource->tick()` 未接（4b-3b/4b-3c）；
3. 源 `ServerLevel` 继承 `Level`；Rust 以组合（独立 `ServerLevel` 结构 + 传入 `&mut Level`）表达；
4. `levelEvent(NULL, ...)` 经 `redistributePacket(排除服务器自身 GUID)` 等价于发给全部客户端 → `sink.send_all`；
5. `SetTimePacket.time` 源 `long`，Rust 包字段 `i32`（既有差异）；`_nightMode` 分支未建模（dedicated 默认 false）；
6. `TICKS_PER_DAY=19200`、`SLEEP_DURATION=100`、`MAX_HEALTH=20` 复用既有常量。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Player::is_sleeping_long_enough` 与源等价；
- [x] `ServerLevel::update_sleeping_player_list`/`all_players_sleeping`/`awaken_all_players`/`tick` 与源等价（含跳夜与每 256 tick SetTime）；
- [x] `NetServer` 主循环接入并被端到端测试覆盖；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3a：服务端世界时间与睡眠 tick |
| 新模块 | `mc-net::server_level::ServerLevel`（`all_players_are_sleeping` + `update_sleeping_player_list`/`all_players_sleeping`/`awaken_all_players`/`tick`）；`mc-world::Player::tick_sleep`（源 `Player::tick` 睡眠子集）+ `check_bed` + `is_sleeping_long_enough`；`WAKE_UP_DURATION=10` |
| 集成 | `NetServer.server_level`；`tick`：`run_events` → `tick_server_players`（`Player::tick_sleep` + `ServerPlayer::tick`）→ `update_sleeping_player_list` → `ServerLevel::tick`（`level.tick()` + 每 256 tick `SetTime` + 跳夜/唤醒）→ `flush_outgoing` |
| 行为 | 全睡广播 `LevelEvent(9800)` + `setAllPlayersSleeping`；`isSleepingLongEnough` = `isSleeping && sleepCounter>=100`；跳夜 `time=(t+TICKS_PER_DAY)-(t+TICKS_PER_DAY)%TICKS_PER_DAY` + `SetTime` + 唤醒（owner `Animate(WAKE_UP)` + `health/lastHealth=20` + 广播 `SetHealth(20)`）；`(time & 255)==0` 广播 `SetTime` |
| 测试 | `mc-world` `golden_player` **27/27**（+1 `is_sleeping_long_enough`）；`mc-net --lib` **298/298**（+6 `server_level`）；`mc-server` `net_server_loopback` **10/10**（+1 睡眠→跳夜→唤醒端到端；Ready SetTime 断言适配世界时间推进）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) 源 `setAllPlayersSleeping()` 把 `sleepCounter=0`，跳夜依赖 `Player::tick` 的 `sleepCounter++`（本卡补 `tick_sleep`），否则全睡后永远不满足 `isSleepingLongEnough`；(2) 源 `Player::tick` 的白天/床检查会在睡眠中 `isDay()` 或床被破坏时自动起床 → 端到端测试需夜晚 + 有效床方块；(3) 世界 tick 后 `level.time` 不再恒 0，Ready 的 SetTime 断言须按处理时的时间；(4) 源 `updateSleepingPlayerList` 在玩家入睡/起床时调用，Rust 每 tick 收敛（差异登记） |
| 后续 | PORT-NET-107：4b-3b 实体 tick 接线（`Level::tickEntities` + 掉落/广播 + `sendEntityData`）；PORT-NET-108：4b-3c mob spawner / `tickTiles` / `ChunkSource::tick` |

