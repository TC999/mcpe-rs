---
id: PORT-NET-121
title: "ADR-002 阶段 4c 后续-4：窗口联机主循环入口（RemoteWindowApp：winit/wgpu + MultiplayerSession 每帧 runEvents + 20Hz 世界 tick + 区块渲染）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/main.rs
  - docs/rewrite/tasks/PORT-NET-121.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-120]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-117 §0「不在本卡」第 2 项）

`Game`/winit 窗口主循环的联机入口：把 `MultiplayerSession` 接入现有 winit + wgpu 窗口应用（`play_window.rs`），
每帧驱动 `runEvents` + 20Hz 世界 tick + 区块渲染。源 `Minecraft::update`（Minecraft.cpp:434-506）的窗口主循环结构。

## 1. 目标

1. `crates/mc-client/src/play.rs`：新增 `pub fn build_remote_meshes(level: &Level, pcx: i32, pcz: i32) -> Vec<ChunkMeshEntry>`：
   按玩家所在区块构建视距（`VIEW_CHUNKS`）内**已加载**区块的网格（复用 `WorldRender` + `rebuild_chunk`）；
2. `crates/mc-client/src/play_window.rs`：新增 `pub struct RemoteWindowApp`（`PlatformApp`）与 `pub fn run_session(session: MultiplayerSession)`：
   - `on_window_created`：`SurfaceContext::new` + `Renderer::new(..., &textures)`；
   - `on_input(Redraw)` → `update()`：`session.tick(now_ms)`（每帧 `runEvents` 语义）→ `FrameClock::poll_ticks()` 个 tick 各调用 `session.tick_level()`；
     玩家跨区块或每 20 tick（近似 ChunkData 到达）重建并上传视距内已加载区块网格；
   - `on_redraw` → 渲染：相机 = 本地玩家（`Camera::from_player`），清屏色同窗口应用，按 opaque → alpha_test → blend 三层绘制；
   - `Resize`/`CloseRequested` 同 `WindowApp`；
3. `crates/mc-client/src/main.rs`：`--connect <host:port>` 默认进入**窗口联机模式**（connect 成功 → `play_window::run_session`）；
   `--connect ... --headless` 保留 PORT-NET-117 的 headless 循环（`--ticks` 仅 headless 生效）；
4. 测试与冒烟：`play.rs` 单元（网格构建）；真实 server + `--connect --headless --ticks` 回归；真实 server + 窗口模式进程存活冒烟。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 网格构建 | 空 `Level`；`build_remote_meshes(&level, 0, 0)` | 空 `Vec` | L1 |
| 2 | 网格构建 | `ensure_chunk(0,0)` + `set_tile(1,10,1,1)`；`build_remote_meshes(&level, 0, 0)` | 1 项，`cx=0,cz=0`，`buffers=None` | L1 |
| 3 | 网格范围 | 仅 `pcx±VIEW_CHUNKS`、`pcz±VIEW_CHUNKS` 内且 `has_chunk` 的区块 | 未加载区块跳过 | L1 |
| 4 | 每帧网络 | `RemoteWindowApp::update()` | 每帧调用 `session.tick(now_ms)`（`runEvents` 语义，源 Minecraft.cpp:459-461） | L1 |
| 5 | 20Hz 世界 tick | `clock.poll_ticks()` 返回 n | 调用 n 次 `session.tick_level()`（`tickEntities` + 客户端 `tick`） | L1 |
| 6 | 相机 | 本地玩家存在 | 渲染相机 = `Camera::from_player(本地玩家)`（源 `_levelGenerated` 的 `cameraTargetPlayer = player`） | L1 |
| 7 | 入口路由 | `--connect host:port`（无 `--headless`） | 先 connect，成功后启动 `WindowRunner<RemoteWindowApp>` | L1 |
| 8 | headless 回归 | `--connect 127.0.0.1:18081 --headless --name Steve --guid 2002 --ticks 1500` + 真实 server | `multiplayer ok: ticks=1500 logged_in=true seed=Some(42) chunks=256 all_chunks=true player=Some((128.5, 80.759995, 128.5))` | L1 |
| 9 | 窗口冒烟 | 真实 server + `--connect 127.0.0.1:18082`（无 `--headless`） | `mcpe-rs` 窗口进程存活 6s+（未报窗口启动失败），手动结束 | L1 |

## 3. 源行为笔记

- `Minecraft::update`（Minecraft.cpp:434-506）：每帧 `raknetInstance->runEvents(netCallback)`（:459-461）→ `timer.ticks` 个 `tick(i, toTick-1)`（:463-466）→ `if (level && !isGeneratingLevel) level->updateLights();`（:469-470）→ 渲染；
- `Minecraft::tick`（:508-602）：`level->tickEntities(); level->tick();`（:563-565）；`gameRenderer->tick`/`levelRenderer->tick`（:554-558）；
- `Minecraft::_levelGenerated`（:1337-1384）：`this->cameraTargetPlayer = player;`（:1363）；
- 现有 `WindowApp`（play_window.rs）：`on_input(Redraw)` → `PlayApp::update()`（`FrameClock::poll_ticks` → `Game::tick` + 按需重建网格/上传）；`on_redraw` → 3D 主通道 + HUD/粒子 + 音效；
- `PlayApp::update`（play.rs:1039-1055）：`poll_ticks` → `Game::tick` × n → 玩家跨区块/脏 → `build_chunk_meshes`；
- `Game::build_chunk_meshes`（play.rs:724-742）：`WorldRender` + `rebuild_chunk`（`VIEW_CHUNKS` 半径内 `has_chunk` 的区块）；
- `Camera::from_player`（play.rs:49-59）：eye = pos + EYE_HEIGHT。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：新增 `pub fn build_remote_meshes(level: &Level, pcx: i32, pcz: i32) -> Vec<ChunkMeshEntry>`（与 `Game::build_chunk_meshes` 同构造：`WorldRender { level }`、`rebuild_chunk(&render, (cx*16,0,cz*16), (16,128,16))`、`buffers: None`）；不修改 `Game::build_chunk_meshes`；
- `crates/mc-client/src/play_window.rs`：
  - `RemoteWindowApp { session, ctx, renderer, uploaded, pending_close, textures, clock: FrameClock, start: Instant, last_chunk, rebuild_ticks }`；
  - `update()`：`session.tick(self.start.elapsed().as_millis() as u64)` → `let ticks = self.clock.poll_ticks(); for _ in 0..ticks { self.session.tick_level(); }` → `local_player_pos()` → 计算 `pcx/pcz`；`moved || periodic(>=20 ticks) || uploaded.is_empty()` 时 `build_remote_meshes(level, pcx, pcz)` + `ctx.gpu.upload_chunk_mesh`；
  - `render_frame()`：相机取会话本地玩家（`Camera::from_player`）；`set_mvp`；清屏 `(0.53,0.70,1.0)` + 深度 1.0；`renderer.bind_group`；三层 pipeline + `uploaded` buffers 逐 layer draw；`frame.present()`；
  - `impl PlatformApp`：`on_window_created`（SurfaceContext + Renderer）、`on_input`（Resize/CloseRequested/Redraw→update）、`on_redraw`（pending_close → exit；render_frame）；
  - `pub fn run_session(session: MultiplayerSession) -> Result<(), winit::error::EventLoopError>`：`WindowRunner::new(RemoteWindowApp::new(session)).run()`；
- `crates/mc-client/src/main.rs`：新增 `connect_target(args) -> Option<(String,u16)>`（host:port 解析）；
  `--connect` 无 `--headless`：解析 → 读取 `--name`/`--guid`（默认 Steve/2002）→ `MultiplayerSession::connect` → `play_window::run_session`；失败打印并退出；
  `--connect ... --headless`：`run_connect`（PORT-NET-117 headless 循环，`--ticks` 生效）；
- 测试：`play.rs` 单元测试 `remote_mesh_tests::build_remote_meshes_only_includes_loaded_chunks`；`cargo test -j 2 -p mc-client` 全绿（lib 57/57）；
- 差异登记：
  1. 窗口联机入口仅渲染已加载区块的 3D 主通道：HUD/粒子/音效/GUI 屏幕/输入转发/本地预测发包未接（源窗口模式含这些；后续卡）；
  2. 网格重建以「玩家跨区块 / 每 20 tick（≈1s）」周期性近似源 `LevelRenderer` 的脏区块标记（ChunkData 到达/UpdateBlock 变更无显式脏标记）；
  3. 相机使用 `Camera::from_player`（当前玩家位置），未套 `FrameClock::alpha()` 的帧插值（源 `GameRenderer` 插值渲染）；
  4. `Minecraft::update` 的 `level->updateLights()` 每帧调用；本入口由 `session.tick_level()` 每 tick 调用（PORT-NET-118 既有帧/刻合一差异）；
  5. 源 `tick` 内 `gameRenderer->tick`/`levelRenderer->tick`/`animateTick` 未接；粒子/音效/屏幕 GUI 未接；
  6. `--connect` 默认语义从 headless 改为窗口（无显示/驱动失败返回错误并提示 `--headless`）；`--ticks` 仅 headless 生效；`--name`/`--guid` 默认 Steve/2002 沿用 PORT-NET-117 差异；
  7. 窗口模式不发送本地输入/移动/放置包（`LocalPlayer`/`GameMode` 网络发送留后续卡）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `play::build_remote_meshes` 仅构建视距内已加载区块（单元测试）；
- [x] `RemoteWindowApp`：每帧 `session.tick` + `poll_ticks` 次 `session.tick_level` + 本地玩家相机 + 三层渲染；`run_session` 入口；
- [x] `main.rs`：`--connect` 默认窗口模式；`--connect --headless` 保持原 headless 行为（真实 server 回归）；
- [x] 窗口模式冒烟：真实 server 下窗口进程启动并存活；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-4：窗口联机主循环入口（winit/wgpu + MultiplayerSession） |
| 实现 | `play.rs`：`build_remote_meshes`；`play_window.rs`：`RemoteWindowApp`（每帧 `session.tick`、20Hz `tick_level`、跨区块/周期网格重建与上传、本地玩家相机、三层渲染）+ `run_session`；`main.rs`：`connect_target` + `--connect` 窗口模式（`--headless` 保留 headless） |
| 测试 | `mc-client --lib` **57/57**（+1 `play::remote_mesh_tests::build_remote_meshes_only_includes_loaded_chunks`）；`multiplayer_loopback` 11/11；`cargo test -j 2 -p mc-client` 全绿 |
| 联调 | headless 回归：真实 server 18081 + `--connect 127.0.0.1:18081 --headless --name Steve --guid 2002 --ticks 1500` → `multiplayer ok: ticks=1500 logged_in=true seed=Some(42) chunks=256 all_chunks=true player=Some((128.5, 80.759995, 128.5))`；窗口冒烟：真实 server 18082 + `--connect 127.0.0.1:18082`（无 --headless）→ `mcpe-rs` 窗口进程存活 6s+ 后手动结束 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 阶段 4c 全部后续完成；HUD/粒子/音效/输入转发、脏区块标记等留后续卡 |
