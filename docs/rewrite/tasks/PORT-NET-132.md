---
id: PORT-NET-132
title: "ADR-002 阶段 4c 后续-15：missTime 冷却与 StartGame 前占位 HUD 隐藏"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-132.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-131]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（PORT-NET-127 §4 差异 2 + PORT-NET-122 §4 差异 6）

- 源 `Minecraft::missTime`：`Minecraft::tick` 开头 `if (missTime > 0) missTime--;`（:509）；左键未命中且非创造 → `missTime = 10`（:963-966）；`missTime > 0` 时左键 REMOVE 直接返回（:930-931/:955-957）；
- 源 StartGame 之前无 level/player（`ClientSideNetworkHandler::handle(StartGamePacket*)` 才创建）；窗口联机入口此前用占位玩家照样构建并绘制 HUD。

## 1. 目标

1. `Game` 新增 `pub miss_time: i32`（两构造器置 0）；
   - `tick_local_controls` 顶部递减（源 `Minecraft::tick`:509）；
   - `handle_input` 左键按下：`miss_time > 0` → 直接返回（不改 mouse_left/不触发动作）；命中方块 → 既有 `start_destroy` + `swing_local`；未命中且非创造 → `miss_time = 10`；
2. `Game::is_remote_synced()`（`remote.is_some() && remote_synced`）；`PlayApp::hud_batches` 在「remote 且未同步」时直接返回空（不显示占位玩家 HUD）；
3. 测试：`remote_miss_time_set_and_decrements`（StartGame 前 `!is_remote_synced` → 同步后 true；未命中左键 `miss_time=10`；再次左键被忽略；`tick` 后 9）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 未命中置冷却 | 已同步联机 Game（Survival），`hit=None`，左键按下 | `miss_time == 10`；不触发 destroy/swing | L1 |
| 2 | 冷却期间忽略 | 紧接着再左键按下 | `miss_time` 仍 10；不触发动作 | L1 |
| 3 | 冷却递减 | 一次 `game.tick()` | `miss_time == 9` | L1 |
| 4 | 占位 HUD 隐藏 | `Game::new_remote`（StartGame 前） | `is_remote_synced() == false`；`PlayApp::hud_batches` 返回空 | L1 |
| 5 | 同步后正常 | StartGame + `tick_network` | `is_remote_synced() == true`；HUD 恢复（既有测试） | L1 |

## 3. 源行为笔记

- `Minecraft::tick`（Minecraft.cpp:508-509）：`if (missTime > 0) missTime--;`；
- `Minecraft::handleMouseAction`（:930-940）：`if (button == MouseAction::ACTION_LEFT && missTime > 0) return;`；`down && hitResult.type == TILE && left && !indirectHit` → `continueDestroyBlock` + crack + `player->swing()`；
- `Minecraft::handleBuildAction`（:953-966）：`if (action->isRemove()) { if (missTime > 0) return; player->swing(); }`；`if (!hitResult.isHit()) { if (action->isRemove() && !gameMode->isCreativeType()) missTime = 10; }`；
- `ClientSideNetworkHandler::handle(StartGamePacket*)`（ClientSideNetworkHandler.cpp:148-168）：StartGame 时才 `new MultiPlayerLevel(...)` / `new LocalPlayer(...)` → `minecraft->setLevel(...)`；
- 源窗口在 StartGame 前显示 `ProgressScreen`（`JoinGameScreen::buttonClicked` → `new ProgressScreen()`）；`Minecraft::update` 在 `level == NULL` 时不 tick 世界。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：
  - `Game.miss_time`（`Game::new`/`new_remote` 置 0）；`tick_local_controls` 顶部递减；
  - `handle_input` MouseButton 0 按下：`if *pressed && self.miss_time > 0 { return true; }` → 设 `mouse_left`；`start_destroy` → `hit.is_some()` 则 `swing_local()`，否则 `!creative` → `miss_time = 10`；
  - `Game::is_remote_synced()`；`PlayApp::hud_batches` 顶部：`if game.remote.is_some() && !game.is_remote_synced() { return Vec::new(); }`；
- 测试：`play.rs` `remote_miss_time_set_and_decrements`；
- 差异登记：
  1. 源 `handleMouseAction` 与 `handleBuildAction` 两条输入路径各自判 missTime/swing 时序（buildAction 先 swing 后 startDestroyBlock，mouseAction 先 continueDestroyBlock 后 swing）；Rust 单一 `handle_input` 合并为 start_destroy 后 swing（沿用 PORT-NET-127 既有顺序，登记差异）；
  2. 源 missTime=10 仅在 `handleBuildAction` 的 REMOVE 分支；Rust 在 `handle_input` 左键未命中且非创造时设置；
  3. StartGame 前窗口仅隐藏 HUD：天空清屏/空世界仍渲染（源为 ProgressScreen 覆盖屏）；占位玩家对象仍存在于 `Game`（仅不可见）；
  4. 单机模式同样计入 missTime（源单机同路径；既有 s1_play 全绿）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `miss_time` 置 10/冷却拦截/逐 tick 递减与源行为对应；
- [x] StartGame 前 `is_remote_synced()==false` 且 HUD 批次为空，同步后恢复；
- [x] 单元测试通过；`cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-15：missTime 冷却 + StartGame 前占位 HUD 隐藏 |
| 实现 | `play.rs`：`Game.miss_time`（递减/拦截/置 10）、`Game::is_remote_synced`、`PlayApp::hud_batches` remote 未同步返回空 |
| 测试 | `mc-client --lib` **63/63**（+1 `remote_miss_time_set_and_decrements`）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、未触发动作包等） |
