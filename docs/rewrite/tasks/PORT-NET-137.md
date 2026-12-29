---
id: PORT-NET-137
title: "ADR-002 阶段 4c 后续-20：STOP_SLEEPING / ContainerClose 触发链路（床交互 + InBedScreen + 容器界面）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/player.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/window_ui.rs
  - crates/mc-client/src/multiplayer.rs
  - crates/mc-client/tests/multiplayer_loopback.rs
  - docs/rewrite/tasks/PORT-NET-137.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-136]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-135 §4 差异 10 的两个窗口触发点）

`PlayerAction(STOP_SLEEPING)` 与 `ContainerClose` 的客户端动作层已在 PORT-NET-135 实现，
但这张卡之前缺少窗口触发点：床交互/`InBedScreen`、`ContainerOpenPacket`→容器界面。

## 1. 目标

1. `mc-world::Player::start_sleep_in_bed(level, x, y, z) -> i32`（源 `Player.cpp:75-133`）+ `bed_sleeping_result` 常量；
2. `Game::use_tile_on_client`（源 `Tile::use` 子集）：床（BedTile::use）、Chest/Furnace/Workbench/Stonecutter 容器；
   `Game::use_item_on` 在发包后、物品判定前调用（源 `GameMode::useItemOn:96-99`：方块的 use 优先于物品使用）；
3. `Game::use_bed`（源 BedTile::use:19-91）：已睡+同一张床 → `stop_sleeping(false,true,true)`；
   客户端（联机）直接返回；单机做头部方块归一化、占用检查、`start_sleep_in_bed`、`setOccupied`、`pending_in_bed_screen`；
4. 单机容器：非创造模式命中 Chest/Furnace/Workbench/Stonecutter → `pending_container_screen`（ContainerOpenRequest）；
   联机客户端直接吞掉（界面由 `ContainerOpenPacket` 打开）；
5. `mc-client::ClientState`：`pending_container_open: Option<ContainerOpenPacket>`、`pending_container_close: bool`；
   `Game::tick_network` 转入 `Game.pending_container_screen` / `pending_server_container_close`；`take_*` 供窗口层消费；
6. `window_ui`：
   - `InBedUi`（源 InBedScreen：单个 "Leave Bed" 按钮；width/2 × int(h*0.2)、y=h-int(h*1.5)、x 居中；无背景；
     `LeaveBed` → `stop_sleeping(true,true,true)`；ESC → `CloseInGameScreen`）；
   - `ContainerUi`（最小容器界面：泥土背景 + 标题；ESC → `CloseContainer(container_id)`；`renderGameBehind=false`）；
   - `WindowScreen::{InBed, Container}`；`ScreenAction::{LeaveBed, CloseContainer(u8), CloseInGameScreen}`；
   - `WindowScreen::key_pressed` 按屏幕类型分派 ESC；`renders_world_behind()`（仅 InBed）；
7. `WindowApp`：
   - `frame_update` 消费 `take_in_bed_screen` / `take_container_screen` / `take_server_container_close`；
   - `apply_screen_action`：LeaveBed → stop_sleeping + 关屏；CloseContainer(id) → `Game::close_container(id)` + 关屏；
     CloseInGameScreen → `screen=None`（世界继续）；
   - `level_generated`：按 `screen.renders_world_behind()` 判断（InBed 渲染世界/HUD；Container 不渲染）；
8. 测试：
   - `window_ui`：`in_bed_screen_layout_and_actions`、`container_screen_esc_closes_with_id`；
   - `play.rs`：`singleplayer_bed_use_starts_sleep_and_stop_wakes`；
   - `multiplayer_loopback`：`remote_game_surfaces_container_open_and_close`。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 单机床入睡 | 夜晚（skyDarken=15）、床（尾 data=0 朝南 + 头 data=8）、玩家在 x+2、hit 床尾 | `use_item_on()` 返回 true；`is_sleeping()`；bed_position=头块坐标；`take_in_bed_screen()` true；头块占用位 |=4 | L1 |
| 2 | 已睡再点同一床 | 同上再调 `use_item_on()` | `is_sleeping()` false；头块占用位清除（`stop_sleeping(false,true,true)`） | L1 |
| 3 | InBed 布局 | 1024x640 → GUI 341x213 | 按钮宽 170、高 42、y=150、x=85；点击返回 id=1 + `LeaveBed`；ESC → `CloseInGameScreen`；renders_world_behind=true | L1 |
| 4 | 容器屏 ESC | `ContainerOpenRequest{id:7,type_:0,size:27,title:"Chest"}` | 渲染首纹理 DIRT 且含 FONT；`renders_world_behind()==false`；ESC → `CloseContainer(7)` | L1 |
| 5 | 联机容器打开 | 服务端发 `ContainerOpenPacket{7,0,27,"Chest"}` | `take_container_screen()` 返回同字段请求 | L1 |
| 6 | 联机容器关闭 | 服务端发 `ContainerClosePacket{7}` | `take_server_container_close()` true（窗口层 → `closeContainer` 发回包 + 关屏） | L1 |

## 3. 源行为笔记

- `GameMode::useItemOn`（GameMode.cpp:96-99）：`if (t > 0 && Tile::tiles[t]->use(level,x,y,z,player)) return true;`；
- `BedTile::use`（BedTile.cpp:19-91）：已睡且床位匹配（≥2 维相同、最大距离<3）→ `stopSleepInBed(false,true,true)`；`if (level->isClientSide) return true;`；头部方块归一化；occupied 检查；`player->startSleepInBed(x,y,z)` → OK 则 `setOccupied(true)`；NOT_POSSIBLE_NOW/NOT_SAFE 显示消息；
- `Player::startSleepInBed`（Player.cpp:75-133）：非客户端检查（睡眠/存活/距离 3/4/3、维度、isDay、附近 BaseEnemy AABB(8,5,8)）；setSize(0.2,0.2)、heightOffset=0.2；床朝向偏移设置位置；playerIsSleeping=true、sleepCounter=0、bedPosition；速度清零；`updateSleepingPlayerList`；entityData 床位置 + PLAYER_SLEEP_FLAG；
- `LocalPlayer::startSleepInBed`（:479-486）：OK → `setScreen(new InBedScreen())`；
- `InBedScreen`（InBedScreen.cpp:15-49）：`bWakeUp = Button(1, "Leave Bed")`；width/2、int(h*0.2)、y=h-int(h*1.5)、x 居中；render 仅 `Screen::render`；buttonClicked → `stopSleepInBed(true,true,true)` + `setScreen(NULL)`；
- `ChestTile::use`（ChestTile.cpp:275-307）/ `FurnaceTile::use`（FurnaceTile.cpp:80-88）：isClientSide → return true；否则 `player->openContainer/openFurnace`；
- `LocalPlayer::openContainer/openFurnace/startCrafting/startStonecutting`（LocalPlayer.cpp:417-443）：非创造模式 → 对应 Screen；
- `ClientSideNetworkHandler::handle(ContainerOpenPacket*)`（:820-839）：FURNACE → openFurnace；CONTAINER → openContainer；`containerMenu->containerId = packet->containerId`；
- `ClientSideNetworkHandler::handle(ContainerClosePacket*)`（:841-846）：`player->closeContainer()`；
- `LocalPlayer::closeContainer`（:220-227）：isClientSide 发 `ContainerClosePacket(containerMenu->containerId)`；`super::closeContainer`；`setScreen(NULL)`；
- `BaseContainerScreen::keyPressed(ESC)`（BaseContainerScreen.h:33-38）：`player->closeContainer()`；
- `ChestScreen::renderGameBehind()`（ChestScreen.cpp:393-396）：false；
- `Minecraft::setScreen` 释放鼠标；`GameRenderer::render`：`isLevelGenerated()` true 时按 `renderGameBehind` 决定是否渲染关卡/HUD。

## 4. 映射设计

- `crates/mc-world/src/entity/player.rs`：`bed_sleeping_result` 常量模块 + `Player::start_sleep_in_bed`；
- `crates/mc-client/src/play.rs`：`ContainerOpenRequest`；`Game` 字段 `pending_in_bed_screen/pending_container_screen/pending_server_container_close`；`take_*`；`use_tile_on_client`、`use_bed`；`use_item_on` 分发；`tick_network` 消费 `ClientState.pending_container_*`；
- `crates/mc-client/src/multiplayer.rs`：`ClientState.pending_container_open/pending_container_close`（`handle_container_open/close` 写入）；
- `crates/mc-client/src/window_ui.rs`：`InBedUi`/`ContainerUi`/`WindowScreen` 新变体/动作/ESC 分派/`renders_world_behind`；
- `crates/mc-client/src/play_window.rs`：消费窗口请求、动作执行、`level_generated`、`close_container_screen`；
- `crates/mc-client/tests/multiplayer_loopback.rs`：新测试 `remote_game_surfaces_container_open_and_close`；
- 差异登记：
  1. 单机 `BedTile::use` 的 `dimension->mayRespawn()` 炸弹分支省略（0.6.1 仅 Overworld，恒可重生）；`displayClientMessage("This bed is occupied"/"You can only sleep at night"/"You may not rest now...")` 的单机 HUD 消息未接；
  2. `Player::start_sleep_in_bed`：`setBedOffset` 渲染偏移字段（bedOffsetX/Z）未建模；`updateSleepingPlayerList`（睡眠名单/LevelEvent/时间跳转）未建模；
  3. `use_bed` 单机附近敌人检查按 AABB(x±8,y±5,z±8) 坐标范围近似源 `getEntitiesOfClass(BaseEnemy, AABB)`（未做精确 AABB 相交）；
  4. 容器界面为最小窗口呈现（泥土背景+标题）；源 ChestScreen/FurnaceScreen 的物品槽位/拖拽/标签/关闭按钮/容器物品渲染未移植；
  5. 单机容器打开：`ContainerMenu`（容器内容）未建模，`container_id` 占位 0（单机关闭不发包，等价源 `level.isClientSide==false` 不发包）；
  6. 联机容器关闭由服务器包触发时，窗口层经 `close_container` 回发 ContainerClosePacket（与源 `handle(ContainerClose) → closeContainer() → 客户端再发 ContainerClosePacket` 行为一致）；
  7. 无窗口 GPU 自动化测试：窗口层逻辑（请求消费/动作）由单元与 loopback 覆盖，渲染冒烟未跑；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 单机床交互经 `use_item_on` 触发入睡并弹 InBedScreen 请求；再点床/Leave Bed → STOP_SLEEPING 路径（客户端动作层既有）与床占用清除；
- [x] 联机 `ContainerOpenPacket` → 容器屏请求、`ContainerClosePacket` → 关闭请求；容器屏 ESC → `close_container`（ContainerClosePacket 发送）；
- [x] InBedScreen 布局/按钮/ESC 与源一致（L1 单元测试）；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client -p mc-world`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-20：STOP_SLEEPING / ContainerClose 触发链路（床交互 + InBedScreen + 容器界面） |
| 实现 | `mc-world::Player::start_sleep_in_bed`；`play.rs`：`use_tile_on_client`/`use_bed`/`ContainerOpenRequest`/`take_*`/`tick_network` 容器请求；`multiplayer.rs`：`ClientState.pending_container_open/close`；`window_ui.rs`：`InBedUi`/`ContainerUi`/ESC 分派；`play_window.rs`：请求消费/动作/`level_generated` |
| 测试 | `mc-client --lib` **78/78**（+2 `window_ui`、+1 `singleplayer_bed_use_starts_sleep_and_stop_wakes`）；`multiplayer_loopback` **14/14**（+1 `remote_game_surfaces_container_open_and_close`）；`cargo test -j 2 -p mc-client -p mc-world` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 用户剩余差异 3（prepareLevel 本地预览生成/线程化 setLevel/存档与 loadedPlayerTag）；差异 4、5 |
