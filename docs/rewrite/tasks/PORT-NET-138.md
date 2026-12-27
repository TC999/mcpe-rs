---
id: PORT-NET-138
title: "ADR-002 阶段 4c 后续-21：客户端世界准备（线程化 setLevel/prepareLevel + 进度屏）与存档（level.dat / loadedPlayerTag / 区块）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/worldgen.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/worldgen.rs
  - crates/mc-client/src/world_storage.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/src/main.rs
  - docs/rewrite/tasks/PORT-NET-138.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-137]
equivalence: L1
estimate: 0.75d
---

## 0. 范围（用户剩余差异 3）

`prepareLevel` 本地预览生成、线程化 `setLevel`、存档与 `loadedPlayerTag`。

## 1. 目标

1. `mc-world::worldgen::generate_chunks_with_progress(level, seed, radius, progress)`：
   逐区块回报 `100 * pp / max`（源 `prepareLevel` 的 `progressStagePercentage = 100 * pp++ / Max`，Minecraft.cpp:376）；
   `generate_chunks`/`generate_world` 走 `&mut |_| {}`；
2. `Game`：
   - `from_level(level, seed)`（`new` 复用）：以已生成 Level 建玩家（源 `_levelGenerated`）；`level.seed = seed`；
   - `new_empty()`：空 Level + 占位玩家（线程化准备期占位应用）；`new_remote` 复用同一构造；
   - `save_world(dir) -> bool`：写 `chunks.dat`（RegionFile：已加载区块 `cx&31, cz&31`）、`level.dat`（`LevelData` + `Player` compound）、
     `player.dat`、`entities.dat`（mobs）；
   - `load_world(dir) -> Option<Game>`：读 `level.dat`（种子/时间/出生点/game_type/`loaded_player_tag`）与 `chunks.dat` 区块（重算高度图）；
     有 `loadedPlayerTag` → `player->load(tag)`（Entity::load + 玩家附加数据 + abilities + Score/睡眠字段）；
     否则 `LevelData::setLoadedPlayerTo`（playerDataVersion==1）；恢复创作模式/abilities；`player.reset_pos(false)`（源 `_levelGenerated`）；
3. 新模块 `mc-client::world_storage`：`player_tag` / `apply_player_tag` / `save_world` / `load_world_data`（复用 `mc-world::storage::*`）；
4. `PlayApp`：`new_placeholder()`、`new_prepared(level, seed)`、`from_game` 公开；
5. `LevelPrepare`（mc-client play.rs）：后台线程 `prepareLevel` 等价（`generate_chunks_with_progress` → `mpsc` 交回 Level，`AtomicI32` 进度）；
   `WindowApp::new_prepared(seed)`：占位应用 + `ProgressScreen`（status 1 "Building terrain", progress 0）+ 启动线程；
   `frame_update` 轮询：更新 `ProgressUi.progress`；完成后 `PlayApp::new_prepared(level, seed)` + 关屏 + 可选保存；期间跳过世界 tick（源 `isGeneratingLevel` 提前返回）；
   `run(seed)` 改用 `new_prepared`（源 `selectLevel` → 线程化 `setLevel`）；
6. `--world <dir> [--seed N]`：`WindowApp::run_world`——已有存档 → `Game::load_world`；否则 `new_prepared` + 完成时保存；
   窗口关闭（`CloseRequested`）时保存（`save_dir` 且 level 已生成）；
7. 测试：
   - `window_ui`/`play` 现有测试全绿；`threaded_level_prepare_reports_progress_and_builds_game`（线程进度 88（3x3 区块）= 100*8/9、区块 9、`Game::from_level` 落地）；
   - `save_and_load_world_applies_loaded_player_tag`（save → load：seed/time/区块方块/health/score/床字段/inventory/abilities）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 线程准备进度 | `LevelPrepare::start(12345, 1)` | 3x3 区块；完成后 `progress()==88`；`level.chunks.len()==9` | L1 |
| 2 | 预生成建 Game | `Game::from_level(level, 12345)` | 1 个玩家、位于地表（y>1）、`level.seed==12345` | L1 |
| 3 | 存档读回 | `Game::new` 修改 time/tile/玩家状态 → `save_world(dir)` → `load_world(dir)` | seed/time/方块/health/score/床字段/inventory/abilities 一致 | L1 |
| 4 | loadedPlayerTag 优先 | level.dat 含 `Player` compound（`save_level_data(dir, ld, Some(&tag), ...)`） | 读回走 `apply_player_tag`（inventory/abilities/Score/睡眠字段恢复） | L1 |
| 5 | level.dat 轮转 | 两次保存/读取 | 使用既有 `save_level_data`/`read_level_data`（level.dat_old 回退） | L1 |

## 3. 源行为笔记

- `Minecraft::selectLevel`（Minecraft.cpp:250-267）：`storageSource->selectLevel(levelId,false)` → `setLevel(level,"Generating level")` → `setIsCreativeMode(levelData.gameType==Creative)`；
- `Minecraft::setLevel`（:269-312）：`threadedLevelCreation=true` → `isGeneratingLevel=true; generateLevelThread=new CThread(prepareLevel_tspawn)`；
- `Minecraft::prepareLevel`（:359-432）：`progressStageStatusId=1`；16×16 区块循环 `progressStagePercentage = 100*pp++/Max`、`getTile(x,64,z)` 触发生成 + `while(updateLights())`；
  之后 `status=3`（Saving chunks）：新关卡 `setInitialSpawn/saveLevelData/saveAll(false)/saveGame`，旧关卡 `saveLevelData/loadEntities`；`progress=-1; status=2`（Preparing）→ `level->prepare()`；结束 `status=0`；
- `prepareLevel_tspawn`/`generateLevel`（:1318-1335）：线程结束后 `isGeneratingLevel=false`；
- `Minecraft::tick`（:537-545）：`isGeneratingLevel` 提前返回；`!_hasSignaledGeneratingLevelFinished` 时 `_levelGenerated()`；
- `_levelGenerated`（:1337-1384）：建/取 player、`levelRenderer/particleEngine->setLevel(level)`、`level->validateSpawn()`、`level->loadPlayer(player,true)`、非客户端 `player->resetPos(false)`、`cameraTargetPlayer=player`；
- `Level::loadPlayer`（Level.cpp:361-376）：`loadedPlayerTag != NULL` → `player->load(tag)` 并清 tag；否则 `levelData.setLoadedPlayerTo(player)`；`addEntity(player)`；
- `LevelData::setLoadedPlayerTag` / `getTagData`（LevelData.cpp:193-199）：level.dat 的 `Player` compound 保留为 `loadedPlayerTag`；`setLoadedPlayerTo`：`playerDataVersion==1` → `playerData.loadPlayer(p)`；
- `Player::addAdditonalSaveData`（Player.cpp:607-629）：inventory/armor/Dimension/Sleeping/SleepTimer/BedPositionX/Y/Z/SpawnX/Y/Z；`LocalPlayer::addAdditonalSaveData`：`Score`；
- `ExternalFileLevelStorage::save`（:329-362）：`saveEntities(level,NULL)` → regionFile 写所有 chunk（`writeChunk(levelChunk->x, levelChunk->z, ...)`）；`load`（:364-449）读 chunk；
- `Minecraft::setScreen`（:1089-1092）：`screen->isInGameScreen() && level` → `level->saveLevelData(); level->saveGame();`；
- `Minecraft::leaveGame`（:314-357）：`level && !isClientSide` → `chunkSource->saveAll(true)`。

## 4. 映射设计

- `crates/mc-world/src/worldgen.rs`：`generate_chunk_region` 增加 `progress: &mut dyn FnMut(i32)`；新增 `generate_chunks_with_progress`；
- `crates/mc-client/src/worldgen.rs`：re-export `generate_chunks_with_progress`；
- `crates/mc-client/src/world_storage.rs`（新）：`player_tag`（Entity::saveWithoutId + Mob/Player 附加 + LocalPlayer Score + Player 睡眠字段 + Abilities）、`apply_player_tag`、`save_world`、`load_world_data`、`LoadedWorld`；
- `crates/mc-client/src/play.rs`：`Game::from_level/new_empty/save_world/load_world`；`LevelPrepare`；`PlayApp::new_placeholder/new_prepared/from_game(pub)`；`Game::new` 复用 `from_level`；`from_level` 写 `level.seed = seed`；
- `crates/mc-client/src/play_window.rs`：`save_dir`/`with_save_dir`/`new_prepared`/`frame_update` 轮询与完成切换/`CloseRequested` 保存/`run_world`/`run` 用 `new_prepared`；
- `crates/mc-client/src/main.rs`：`--world <dir> [--seed N]`；
- 差异登记：
  1. 线程准备只回报区块生成百分比（status 恒 1 "Building terrain"；无 status 3 "Saving chunks"/status 2 "Preparing" 阶段显示）；生成半径沿用 `VIEW_CHUNKS=4`（9×9 区块；源 16×16 缓存区块（CHUNK_CACHE_WIDTH）懒加载——既有 D-4 差异）；
  2. `prepareLevel` 的 `setInitialSpawn`/`prepare()`/`validateSpawn`/`updateLights` 循环未逐项移植（沿用 Rust 出生点 (8,8) 与现有光照；`generate_chunks` 光照收尾在后台线程完成）；
  3. 线程化只覆盖新世界准备（`run(seed)`/`--world` 新档）；`Game::load_world` 读取在调用线程同步完成（源 `selectLevel` 也走线程化 prepareLevel；"旧关卡" loadEntities 分支未接）；
  4. 存档触发：新世界准备完成时保存（仅 `--world`）、窗口关闭时保存（`--world`）；源 `setScreen` 打开 in-game 屏幕时保存（窗口无 Pause/SelectWorld 屏）；`leaveGame` 未接；默认 `run(seed)` 不落盘（无存档目录）；
  5. 存档内容：`chunks.dat` 全部已加载区块（region 索引 `cx&31, cz&31`；读取时 16..32 映射为负区块坐标以还原客户端 (-4..4) 区块）；`level.dat`（含 `Player` compound → loadedPlayerTag）、`player.dat`、`entities.dat`（mobs）；
     **未保存**：item entities/falling tiles/primed TNT/tile entities；`entities.dat` 读取后**未回放到 Level**（loadEntities → addEntity 未实现）；
  6. `LevelData` 未写 `PlayerDataVersion`/`playerData`（`level.dat` 的 `Player` compound 走 loadedPlayerTag 路径；`setLoadedPlayerTo` 分支仅在手工构造的 LevelData 上可达）；
  7. `player_tag` 不含实体 `id`（Player entity_type 为 0；`apply_player_tag` 不依赖 id）；`Player::add_additional_save_data` 的睡眠字段由 `world_storage::player_tag` 补写；
  8. 读档后 `reset_pos(false)` 保持源行为；`LevelData.game_type` 仅用于恢复 `game_mode.creative` + `init_abilities`（Survival/Default 区分）；
  9. `--world` 为新增 CLI 入口（源有 SelectWorldScreen 持久化流程；窗口 SelectWorld UI 仍未移植）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 线程化世界准备（后台线程 + 进度屏 + 完成后建 Game 并关屏）；`prepareLevel` 进度百分比语义（100*pp/max）；
- [x] 存档 round-trip（level.dat / chunks.dat / player.dat / entities.dat）；`loadedPlayerTag` 读回应用到 Player；
- [x] `--world` 读写入口与关闭时保存；
- [x] 单元测试覆盖进度线程、方块/玩家状态 round-trip；门禁全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-21：线程化世界准备 + 进度屏 + 存档/loadedPlayerTag |
| 实现 | `worldgen::generate_chunks_with_progress`；`play.rs`：`Game::from_level/new_empty/save_world/load_world`、`LevelPrepare`、`PlayApp::new_placeholder/new_prepared`；`world_storage.rs`（新）存档 round-trip；`play_window.rs`：`new_prepared`/`run_world`/保存触发；`main.rs`：`--world` |
| 测试 | `mc-client --lib` **80/80**（+1 `threaded_level_prepare_reports_progress_and_builds_game`、+1 `save_and_load_world_applies_loaded_player_tag`）；`cargo test -j 2 -p mc-client -p mc-world` 全绿；`cargo check --workspace --all-targets` 通过 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 用户剩余差异 4（LevelListener 多播 / tickEntities 插入序 / reEntries / 实体攻击交互）；差异 5（animateTick / 16³ 重建预算 / 同距排序 / isChatting / Startup 渲染） |
