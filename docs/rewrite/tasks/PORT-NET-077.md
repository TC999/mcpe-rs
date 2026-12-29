---
id: PORT-NET-077
title: "阶段 3 接线：客户端 Animate 处理（Swing / WAKE_UP→Player::stopSleepInBed）+ BedTile 辅助 / Level::setData / 同步标志位（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/bed.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/entity/player.rs
  - crates/mc-world/src/entity/synched.rs
  - crates/mc-world/tests/golden_player.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-077.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-005, PORT-NET-009, PORT-NET-070, PORT-WORLD-036]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：`ClientSideNetworkHandler::handle(const RakNetGUID& source, AnimatePacket* packet)`（ClientSideNetworkHandler.cpp:755-782）：

- `if (!level) return;`
- `if (minecraft->player->entityId == packet->entityId) { if (packet->action == AnimatePacket::Swing) return; }`
- `Entity* entity = level->getEntity(packet->entityId); if (!entity || !entity->isPlayer()) return;`
- `Player* player = (Player*) entity;`
- `switch (packet->action) { case Swing: player->swing(); break; case WAKE_UP: player->stopSleepInBed(false, false, false); break; default: LOGW(...); }`

支撑移植：
- `Player::stopSleepInBed(bool forcefulWakeUp, bool updateLevelList, bool saveRespawnPoint)`（Player.cpp:135-166）；
- BedTile 辅助：`HEAD_DIRECTION_OFFSETS`/`getDirection`/`isHeadPiece`/`isOccupied`/`setOccupied`/`findStandUpPosition`（BedTile.cpp:8-13, 93-101, 165-187, 207-213）；
- `Level::setData`（Level.cpp:607-622）；`SynchedEntityData::setFlag/clearFlag/getFlag`（SynchedEntityData.h:193-218）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_animate(None, pkt, local)` | 无动作（源 :757-758） | L1 |
| 自身玩家 + Swing | `local_player_entity_id == Some(packet.entity_id)` 且 action=Swing | 直接 return：不 swing（源 :761-763） | L1 |
| 自身玩家 + WAKE_UP | 同上但 action=WAKE_UP | **不**被自身过滤（源仅过滤 Swing）→ 走 WAKE_UP 分支 | L1 |
| 实体未命中/非玩家 | zombie id / 不存在 id | return：无动作（源 :765-767 `getEntity && isPlayer`） | L1 |
| 命中 Player：Swing | action=Swing(1) | `player.mob.swing()`：swinging=true、swing_time=-1；不改变睡眠状态 | L1 |
| 命中 Player：WAKE_UP | 睡眠中玩家 + 床 (4,64,4) data=4(occupied,dir0) + 石头地面 (3,63,3) | `stopSleepInBed(false,false,false)`：清床 occupied 位（data→0）、站到 (3.5, 64+1.62+0.1, 3.5)、`height_offset=1.62`、size=(0.6,1.8)、`player_is_sleeping=false`、`all_players_sleeping=false`、`sleep_counter=SLEEP_DURATION(100)`、`respawn_position=(3,64,3)`、`has_respawn_position=true`、`entity_data` 清 PLAYER_SLEEP_FLAG 位 | L1 |
| 其它 action | 99 | 无动作（源 default LOGW） | L1 |
| `stop_sleep_in_bed` 未睡眠 | 普通玩家 | no-op（床数据不变） | L1 |
| `stop_sleep_in_bed` forceful=true | 睡眠中玩家 | `sleep_counter=0` | L1 |
| BedTile 辅助 | data=4 / 6 / 2 | direction=data&3；isOccupied=(data&4)!=0；setOccupied 置/清 bit4 且保留方向位；findStandUpPosition 按方向/step/skipCount/地面/上空为空扫描 | L1 |
| `Level::set_data` | data 变化/同值/越界 y/缺区块 | 变化 → true 且只改 metadata（tile id 不变）；其余 false | L1 |
| SynchedEntityData 标志 | set/clear/get | 位索引 `1<<flag`；仅位变化才标脏（item.dirty + is_dirty）；Byte/Short/Int 生效；越界位/缺失 id/非整型项忽略 | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_animate` | 调 handler（level + local_player_entity_id 注入；自身 Swing 过滤） | L1 |
| 端到端 | 登录后 server 单播 Animate(Swing) 再 Animate(WAKE_UP) 到睡眠玩家 | client 先 swing（仍睡眠）→ 再 WAKE_UP 唤醒：床 data→0、sleep_counter=100、pos=(3.5,65.72,3.5) | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(AnimatePacket*)`（:755-782）：自身玩家仅过滤 Swing；`getEntity` 后 `isPlayer()`；Swing → `player->swing()`；WAKE_UP → `player->stopSleepInBed(false, false, false)`；default → LOGW。
- `AnimatePacket`（AnimatePacket.h:6-44）：`Swing = 1`、`WAKE_UP = 3`。
- `Player::stopSleepInBed`（Player.cpp:135-166）：`!isSleeping()` 返回；`setSize(0.6,1.8)`；`setDefaultHeadHeight()`（heightOffset=1.62）；bedPosition 处为 `Tile::bed` 时 `BedTile::setOccupied(...,false)` + `findStandUpPosition(...)`，找到则 `setPos(standUp.x+0.5, standUp.y+heightOffset+0.1, standUp.z+0.5)`；`playerIsSleeping=false`；`!isClientSide && updateLevelList` 时 `updateSleepingPlayerList()`；`forcefulWakeUp ? sleepCounter=0 : SLEEP_DURATION`；`if (true || saveRespawnPoint)` 总是 `findStandUpPosition` → `setRespawnPosition`；`entityData.clearFlag(DATA_PLAYER_FLAGS_ID, PLAYER_SLEEP_FLAG)`；`allPlayersSleeping=false`。
- `BedTile`：`HEAD_DIRECTION_OFFSETS = {{0,1},{-1,0},{0,-1},{1,0}}`（:8-13）；`setOccupied` 读 data → 置/清 `OCCUPIED_DATA(0x4)` → `level->setData`；`findStandUpPosition`：`step 0..=1`，`startX = x - ox*step - 1`、`startZ = z - oz*step - 1`，3×3 扫描 `isSolidBlockingTile(x,y-1,z) && isEmptyTile(x,y,z) && isEmptyTile(x,y+1,z)`，`skipCount` 递减；`isHeadPiece = data & 0x8`。
- `Level::setData`（Level.cpp:607-622）：`setDataNoUpdate`（bounds/chunk/data 变更）→ `tileUpdated`（listeners + updateNeighborsAt）；`LevelChunk::setData`（:373-377）仅写 data（不标 unsaved/updateMap）。
- `SynchedEntityData::setFlag/clearFlag`（SynchedEntityData.h:193-212）：`data |= 1<<flag` / `data &= ~(1<<flag)`，旧位与新位不同才 `markDirty`；`getFlag`（:213-218）。`PLAYER_SLEEP_FLAG = 1`（Player.h:39）、`SLEEP_DURATION = 100`（Player.h:46）。
- `isSolidBlockingTile`（Level.cpp:1693-1698）：material.isSolidBlocking && isCubeShaped（Rust `Level::is_solid_blocking_tile` 已存在）；`isEmptyTile` = getTile==0。

## 4. 映射设计

- 新增 `crates/mc-world/src/bed.rs`（`lib.rs` 导出）：`BED_TILE_ID=26`、`HEAD_PIECE_DATA/OCCUPIED_DATA/HEAD_DIRECTION_OFFSETS`、`direction`、`is_head_piece`、`is_occupied`、`set_occupied`（经 `Level::set_data`）、`find_stand_up_position(...) -> Option<(i32,i32,i32)>`（源 bool+out 参数的 Rust 等价）。
- `crates/mc-world/src/level.rs`：`set_data(x,y,z,data) -> bool` 对应 `Level::setData/setDataNoUpdate`（仅写 metadata，不触发光效/无 listener）。
- `crates/mc-world/src/entity/synched.rs`：`set_flag/clear_flag/get_flag`（Byte/Short/Int；仅位变化标脏；越界/非整型忽略）。
- `crates/mc-world/src/entity/player.rs`：`PLAYER_SLEEP_FLAG=1`、`SLEEP_DURATION=100` 常量；`stop_sleep_in_bed(&mut self, level: &mut Level, forceful_wake_up, update_level_list, save_respawn_point)` 按源顺序（床 occupied 清除、站位查找、set_pos、size/height、睡眠标志/计数、respawn、entity_data 清标志、all_players_sleeping=false）。
- `crates/mc-net/src/client_handler.rs`：`handle_animate(level, packet, local_player_entity_id)`：level? → 自身玩家+Swing 过滤 → 仅 players 表查找 → Swing `mob.swing()` / WAKE_UP clone+`stop_sleep_in_bed(level,false,false,false)` 写回；`ClientNetworkCallback` 实现 `handle_animate` 转发（注入 `local_player_entity_id`）。
- 差异（登记）：
  1. 源 `minecraft->player` 直接解引用（NULL 为 UB）；Rust 以 `local_player_entity_id: Option<i32>` 注入，None 时跳过自身过滤；
  2. 源 `level->getEntity && isPlayer` 统一表；Rust 只在 `level.entities`（players）查找（找不到=不存在/非玩家）；
  3. default 分支 `LOGW(\"Unknown Animate action: %d\\n\")` 为日志 → Rust 无动作；
  4. `stopSleepInBed` 的 `level->updateSleepingPlayerList()`（ServerLevel.cpp:12-28 汇总名单并发 ALL_PLAYERS_SLEEPING）：Rust Level 未建模 sleeping list/LevelEvent → `update_level_list` 无效果；客户端调用点传 false，不影响本卡；服务端 STOP_SLEEPING 待后续卡；
  5. `Level::set_data` 无 `_listeners`（tileChanged 广播由网络层显式处理）、`updateNeighborsAt` 未建模（数据变化不改光效/邻居；Rust `Level` 既有模式）；
  6. `synched` 标志模板强转 → Rust 仅 Byte/Short/Int 项，越界位/其它类型忽略（安全等价）；
  7. `findStandUpPosition` 源 bool+out → Rust Option；未找到时源 `newRespawnPos` 保持默认 (0,0,0) → Rust `unwrap_or((0,0,0))`；
  8. 源 `if (true || saveRespawnPoint)` 恒真 → Rust 总是设置重生点（保留源行为，参数 `save_respawn_point` 忽略）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `handle_animate` 覆盖 level 缺失 / 自身玩家 Swing 过滤 / 自身玩家 WAKE_UP 不被过滤 / 未命中 / 非玩家 / Swing / WAKE_UP / 未知 action
- [x] WAKE_UP 调用 `stop_sleep_in_bed(false,false,false)`：床 occupied 清除、站位 (3,64,3) → 坐标 (3.5,65.72,3.5)、睡眠标志/计数、重生点、entity_data 清 PLAYER_SLEEP_FLAG
- [x] `Player::stop_sleep_in_bed` 未睡眠 no-op / forceful 计数分支
- [x] `bed` 辅助（direction/occupied/head/setOccupied/findStandUpPosition skipCount 与阻挡）
- [x] `Level::set_data`（变化/同值/越界/缺区块）
- [x] `SynchedEntityData` 标志位（置/清/查、仅变化标脏、Byte/Short/Int、越界忽略）
- [x] `ClientNetworkCallback::handle_animate` 转发
- [x] 端到端：登录后 server 单播 Swing → swing 且仍睡眠；WAKE_UP → 唤醒 + 床数据清 + 位置
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 Animate + stopSleepInBed/BedTile/Level::setData/SynchedEntityData 标志位 |
| 测试 | `golden_player` **24/24**（新增 4：`bed_helpers_occupancy_direction_and_stand_up_search`、`level_set_data_updates_metadata_only`、`synched_flag_helpers_set_get_clear_and_dirty`、`player_stop_sleep_in_bed_clears_bed_and_finds_stand_up_position`）；`mc-net --lib` **234/234**（新增 2：`handle_animate_swing_and_wake_up`、`client_network_callback_forwards_animate`）；`raknet_instance_handlers` **25/25**（新增 `client_animate_swing_and_wake_up_after_login`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | `PLAYER_SLEEP_FLAG=1` 是**位索引**（`setFlag` 做 `1<<flag` → 字节值 2），不是位掩码（值 1）；`stopSleepInBed` 的站位搜索用床 data 方向（dir0 → 起点 (x-1,z-1) 3×3 扫描，石头地面 (3,63,3) 命中 (3,64,3)）；唤醒后位置 (3.5, 65.72, 3.5)、sleep_counter=100（forceful=false）、`respawn_position=(3,64,3)`、床 occupied 位清 0。 |
| 后续 | PORT-NET-078：服务端 PlayerAction（RELEASE_USE_ITEM / STOP_SLEEPING；可复用本次 stop_sleep_in_bed，待补 updateSleepingPlayerList）或 Interact（待选） |