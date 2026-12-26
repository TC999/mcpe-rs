---
id: PORT-NET-122
title: "ADR-002 阶段 4c 后续-5：窗口联机并入 PlayApp/WindowApp（HUD/粒子/音效/输入复用 + 脏标记 + 帧插值相机）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/multiplayer.rs
  - docs/rewrite/tasks/PORT-NET-122.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-121]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-121 §4 差异 1/2/3）

- 差异 1：窗口联机入口只渲染 3D 主通道 → 复用 `PlayApp`/`WindowApp` 的 HUD/粒子/音效/输入；
- 差异 2：网格重建以「跨区块/每 20 tick」近似脏区块 → 会话 `level_dirty` 标记由 `ChunkData`/`UpdateBlock`/`Explode`/`StartGame` 驱动；
- 差异 3：相机未套 `FrameClock::alpha()` 插值 → `PlayApp::camera()` 按 `xOld + (x - xOld) * a` 插值。

## 1. 目标

1. `Game` 增加联机模式：`remote: Option<MultiplayerSession>`、`remote_synced`、`remote_start`；
   `Game::new_remote(session)` 用空 Level + 占位玩家支撑 HUD/粒子/相机，StartGame 后换入会话客户端 Level；
2. `Game::tick_network()`（每帧；`PlayApp::update` 开头调用）= 源 `Minecraft::update` 的 `raknetInstance->runEvents(netCallback)`：
   会话 Level 与 `Game.level` 通过 `std::mem::take` 往返，同步 `player_index`、`game_mode.creative`、`level_dirty → geometry_dirty`；
3. `Game::tick` 联机分支 `tick_remote`：复用 `tick_local_controls()`（鼠标转头/WASD/破坏进度/粒子/声音/快捷栏）后执行 `session.tick_level()`
   （`tickEntities` + 客户端 `MultiPlayerLevel::tick`），跳过单机 MobSpawner；单机路径行为不变（抽取共用函数）；
4. `ClientState.level_dirty`（StartGame/ChunkData/UpdateBlock/Explode 置位）→ `PlayApp::update` 重建视距网格；
5. `PlayApp::camera()`：帧插值相机（`clock.alpha()`），`WindowApp::render_frame` 使用；
6. 删除重复的 `RemoteWindowApp`（PORT-NET-121）：`play_window::run_session(session)` = `WindowApp::from_play_app(PlayApp::new_remote(session))`；
   联机窗口自动获得 `WindowApp` 的 HUD（`hud_batches`）、粒子（`particle_batches`）、音效（`drain_sounds`）、输入（`handle_input`）与三层渲染。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 联机构造 | `Game::new_remote(session)` | `remote.is_some()`；空 Level 上占位玩家 1 个（`player_index=0`）；`geometry_dirty=true` | L1 |
| 2 | StartGame 同步 | 会话 `client.handle_start_game(0, pkt{seed=1234,creative,entity=50,pos=(4,66,5)})` 后 `game.tick_network()` | `game.level.seed==1234`；`level.entities.len()==1`；`player_index` 指向 entity 50；`owner==2002`；`game_mode.creative==true`；`geometry_dirty==true` | L1 |
| 3 | 联机世界 tick | `game.tick()`（已同步） | `level.time` +1（客户端 `MultiPlayerLevel::tick`，不跑 MobSpawner/tickTiles）；`tick` 计数 +1 | L1 |
| 4 | 每帧网络 | `PlayApp::update()` | 开头调用 `game.tick_network()` → `session.tick(now_ms)`（每帧 `runEvents`） | L1 |
| 5 | 脏标记 | `handle_chunk_data`/`handle_update_block`/`handle_explode` → `level_dirty=true`；`tick_network` 消费 | `geometry_dirty=true` → `PlayApp::update` 重建网格；`level_dirty=false` | L1 |
| 6 | 插值相机 | `PlayApp::camera()` | x/y/z/y_rot/x_rot 在 `*_old` 与当前值间按 `clock.alpha()` 插值；eye = y + EYE_HEIGHT | L1 |
| 7 | 窗口联机入口 | `--connect ...`（无 `--headless`）→ `run_session` | `WindowApp` + `PlayApp::new_remote`：HUD/粒子/音效/输入/渲染复用（窗口冒烟进程存活） | L1 |

## 3. 源行为笔记

- `Minecraft::update`（Minecraft.cpp:434-506）：每帧 `raknetInstance->runEvents(netCallback)`（:459-461）→ `timer.ticks` 个 `tick(i, toTick-1)`（:463-466）→ `level->updateLights()`（:469-470）→ 渲染（gameMode/render/timer.a）；
- `Minecraft::tick`（:508-602）：`gameMode->tick()`（:518-520）→ `tickInput()`（:528）→ `gui.tick()`（:531）→ `gameRenderer->tick(nTick,maxTick)`/`levelRenderer->tick()`（:554-558）→ `level->tickEntities(); level->tick();`（:563-565）；
- `GameRenderer`（client/renderer/GameRenderer.cpp:124-222）：相机位置按帧插值 a = timer.a（`xOld + (x - xOld) * a` 等，Rust 既有 `particle_render` / `PlayApp::update_particle_camera` 采用同式）；
- `WindowApp`（play_window.rs）：Redraw → `PlayApp::update`（`FrameClock::poll_ticks` → `Game::tick`、按需重建/上传网格）→ `render_frame`（3D 主通道 + HUD/粒子 + 音效）；
- `PlayApp::hud_batches` / `particle_batches` / `drain_sounds` / `Game::handle_input`：单机既有 HUD/粒子/音效/输入实现；
- 源 `LocalPlayer::tick`（LocalPlayer.cpp:95-142）的 `MovePlayer`/`PlayerEquipment` 发包与 `GameMode` 的 `RemoveBlock`/`UseItem` 发包：留 PORT-NET-123（本卡不改）。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：
  - `Game` 字段 `remote`/`remote_synced`/`remote_start`；`Game::new` 初始化 None；`Game::new_remote` 构造空 Level + 占位玩家（`add_player`）+ 相同粒子/音效/快捷栏状态；
  - `Game::tick` 拆为：单机 = `tick_local_controls()` + MobSpawner + `level.tick_entities/tick` + `tick+=1`/`pick`；联机 = `tick_remote()`；
  - `tick_local_controls()`：原单机 tick 的鼠标转头/WASD/ai_step/破坏进度/粒子/声音/快捷栏部分（两模式共用）；
  - `Game::tick_network()`：`if remote.is_some()`：`if remote_synced { session.client.level = Some(take(&mut self.level)) }` → `session.tick(now_ms)` → 若 `session.client.level` 为 Some：`self.level = take(...)`、`remote_synced=true`、按 `local_player_entity_id` 同步 `player_index`、`game_mode.creative = session.client.is_creative`；消费 `level_dirty` → `geometry_dirty`；
  - `tick_remote()`：`if !remote_synced { self.tick += 1; return; }` → `tick_local_controls()` → `session.client.level = Some(take(&mut self.level)); session.tick_level(); self.level = take(...)` → `tick += 1`、`pick()`；
  - `PlayApp::new_remote(session)` / `from_game` 共用纹理/字体/HUD 资源；`PlayApp::update` 开头 `self.game.tick_network()`；`PlayApp::camera()` 插值相机（`Camera::from_player` + `x_old/y_old/z_old/y_rot_o/x_rot_o` × `clock.alpha()`）；
- `crates/mc-client/src/play_window.rs`：删除 `RemoteWindowApp` 及其 `PlatformApp` 实现；`WindowApp::from_play_app(app)`；`render_frame` 相机改用 `self.app.camera()`；`run_session(session)` = `WindowApp::from_play_app(PlayApp::new_remote(session))`；
- `crates/mc-client/src/multiplayer.rs`：`ClientState.level_dirty`（new=false）；`handle_start_game`/`handle_chunk_data`/`handle_update_block`/`handle_explode` 置 true；
- 测试：`crates/mc-client/src/play.rs` `remote_mesh_tests` +1（`remote_game_syncs_level_and_ticks_after_start_game`）；
- 差异登记（本卡后仍余）：
  1. 联机本地输入/预测已复用，但尚未发送 `MovePlayer`/`PlayerEquipment`/`RemoveBlock`/`UseItem`/`PlaceBlock` 等包（PORT-NET-123）；
  2. 网格重建仍是整视距重建（源按脏区块逐个重建）；脏来源覆盖 StartGame/ChunkData/UpdateBlock/Explode；其它包（LevelEvent 等 headless no-op）未标脏；
  3. `Minecraft::tick` 内 `gameRenderer->tick`/`levelRenderer->tick`/`animateTick` 未接（既有窗口差异）；
  4. `level->updateLights()` 由 `tick_level` 每 tick 调用（PORT-NET-118 帧/刻合一既有差异）；
  5. HUD `messages` 仍为空（会话 `handler.messages` 未映射到 `HudInput.messages`）；
  6. StartGame 前窗口显示占位玩家（源该阶段无 level/player）；
  7. 远端玩家/实体渲染复用 PlayApp 现有渲染（无额外差异）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Game::new_remote`/`tick_network`/`tick_remote` 与源 `Minecraft::update`/`tick` 的联机结构等价（每帧 runEvents、20Hz 世界 tick）；
- [x] 窗口联机复用 PlayApp/WindowApp 的 HUD/粒子/音效/输入/渲染，`RemoteWindowApp` 删除；
- [x] `level_dirty` 脏标记驱动网格重建；`PlayApp::camera()` 帧插值；
- [x] 测试通过；`cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 窗口模式冒烟（真实 server）进程存活；证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-5：窗口联机并入 PlayApp/WindowApp（HUD/粒子/音效/输入/脏标记/插值相机） |
| 实现 | `play.rs`：`Game.remote/remote_synced/remote_start`、`Game::new_remote`、`tick_network`、`tick_remote`、`tick_local_controls`、`PlayApp::new_remote/from_game/camera`；`play_window.rs`：删除 `RemoteWindowApp`，`WindowApp::from_play_app`、`run_session` 复用 `PlayApp::new_remote`、渲染用 `self.app.camera()`；`multiplayer.rs`：`ClientState.level_dirty` |
| 测试 | `mc-client --lib` **58/58**（+1 `play::remote_mesh_tests::remote_game_syncs_level_and_ticks_after_start_game`）；`multiplayer_loopback` 11/11；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | PORT-NET-123：联机输入发包（MovePlayer/PlayerEquipment/RemoveBlock/UseItem/PlaceBlock） |
