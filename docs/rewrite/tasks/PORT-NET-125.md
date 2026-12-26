---
id: PORT-NET-125
title: "ADR-002 阶段 4c 后续-8：联机窗口帧级收口（updateLights 每帧 + HUD 消息 aging/同步）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/multiplayer.rs
  - docs/rewrite/tasks/PORT-NET-125.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-124]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-122 §4 差异 4/5）

- 差异 4：`level->updateLights()` 由 `MultiplayerSession::tick_level` 每 tick 调用 → 源为 `Minecraft::update` 每帧调用（Minecraft.cpp:469-470）；
- 差异 5：HUD `HudInput.messages` 恒为空 → 源 `Gui::guiMessages`（addMessage 插入 ticks=0、Gui::tick 每 tick +1、renderChatMessages 读 ticks）。

## 1. 目标

1. `MultiplayerSession::tick_level` 不再调用 `update_lights`；`PlayApp::update` 在 20Hz tick 循环后对 remote 模式执行
   `while self.game.level.update_lights() {}`（源 `Minecraft::update`：`runEvents` → ticks → `level->updateLights()`）；
2. `Game` 新增 `remote_gui_messages: Vec<(String, i32)>`、`remote_last_handler_messages: Vec<String>`；
   `Game::sync_remote_gui_messages()`（`tick_remote` 末尾调用，20Hz 与源 `Gui::tick` 同频）：
   把会话 `handler.messages`（newest-first、≤30）同步到 `(text, ticks)`：新消息 `ticks=0`，旧消息每 tick `+1`；
   支持 handler 头部插入 / 30 条尾部截断（按「handler[k..] == old 前缀」定位新消息数）；
3. `PlayApp::hud_batches` 的 `HudInput.messages`：remote 模式取 `remote_gui_messages`（单机仍空）；
4. 测试：`play.rs` 单元 `remote_game_syncs_gui_messages_with_ticks`（无新消息年龄 +1 / 新消息插入 front ticks=0 / 满 30 条尾部截断后年龄保留）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 消息首次同步 | handler.messages = ["first"] → sync | `remote_gui_messages == [("first", 0)]` | L1 |
| 2 | 无新消息 | 再 sync | `[("first", 1)]`（每 tick +1） | L1 |
| 3 | 新消息插入 | handler.messages.insert(0, "new") → sync | `[("new", 0), ("first", 2)]`（新消息 0；旧消息继续 aging） | L1 |
| 4 | 满 30 条截断 | 30 条 m0..m29 同步后再 insert mnew + truncate(30) → sync | `[("mnew",0),("m0",1),..]`；长度 30 | L1 |
| 5 | updateLights 帧级 | `PlayApp::update`（remote）tick 循环后 | 执行 `level.update_lights()`；`tick_level` 不调用 update_lights | L1 |
| 6 | HUD 消息 | `PlayApp::hud_batches`（remote） | `HudInput.messages == remote_gui_messages`（单机空） | L1 |

## 3. 源行为笔记

- `Minecraft::update`（Minecraft.cpp:434-506）：每帧 `runEvents`（:459-461）→ `timer.ticks` 个 `tick`（:463-466）→ `if (level && !isGeneratingLevel) level->updateLights();`（:469-470）；
- `Gui::tick`（Gui.cpp:225-228）：`for guiMessages: ticks++`；
- `Gui::addMessage`（Gui.cpp:234-254）：（font 宽度折行）→ `message.ticks = 0` → `insert(begin)` → `size > 30` 时 `pop_back`；
- `Gui::renderChatMessages`（Gui.cpp:685-707）：`if (ticks < 20*10 || isChatting)` 显示，alpha 由 ticks 计算（Rust `hud_render::message_alpha`、`:401-416` 已实现同式）；
- `ClientSideNetworkHandler::handle(MessagePacket/ChatPacket)` → `minecraft->gui.addMessage(...)`（Rust `ClientSideNetworkHandler::messages` 队列已实现 newest-first 30 条，PORT-NET-059）。

## 4. 映射设计

- `crates/mc-client/src/multiplayer.rs`：`tick_level` 删除 `while level.update_lights() {}`（改注释：由窗口 `PlayApp::update` 帧级执行）；
- `crates/mc-client/src/play.rs`：
  - `Game` 字段 `remote_gui_messages`/`remote_last_handler_messages`（`Game::new`/`new_remote` 空）；
  - `sync_remote_gui_messages(&mut self)`：读 `session.client.handler.messages`；`old = remote_last_handler_messages`；
    计算 `new_count`（`handler[k..] == old[..handler.len()-k]` 的最小 k；old 空 → handler.len()）；
    按 handler 顺序构建新 Vec：`i < new_count` → ticks 0，否则 `remote_gui_messages[i-new_count].1 + 1`；更新 snapshot；
  - `tick_remote` 在 `send_remote_updates()` 后调用 `sync_remote_gui_messages()`；
  - `PlayApp::update`：tick 循环后 `if self.game.remote.is_some() { while self.game.level.update_lights() {} }`；
  - `PlayApp::hud_batches`：`messages: if game.remote.is_some() { game.remote_gui_messages.clone() } else { Vec::new() }`；
- 测试：`play.rs` `remote_mesh_tests::remote_game_syncs_gui_messages_with_ticks`；
- 差异登记：
  1. 源 `Gui::addMessage` 的 `font->width` 自动折行未建模（handler 直接存原字符串，既有 handler 差异沿用）；
  2. `isChatting` 强制显示未建模（无聊天屏）；
  3. 消息 aging 在 `tick_remote`（20Hz）执行，与源 `Gui::tick`（`Minecraft::tick` 20Hz）同频；网络事件在帧级 `tick_network` 到达、下个 20Hz tick 同步进 HUD（源 `addMessage` 在收包时立刻插队，ticks 0 起算；Rust 最多延迟 1 tick）；
  4. 单机模式 `HudInput.messages` 仍为空（无消息源，既有）；
  5. `animateTick`（源 `Minecraft::tick` :567-570 的环境粒子/音效）仍无 Rust 等价实现（无 `Level::animateTick`），沿用既有差异；
  6. 网格重建仍整视距重建（源按脏区块），沿用 PORT-NET-122 差异（仅粒度/性能，帧结果等价）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `PlayApp::update` remote 模式帧级 `update_lights`；`tick_level` 不含 update_lights；
- [x] `sync_remote_gui_messages` 与源 `Gui::addMessage`/`Gui::tick` 的 ticks 语义等价（含 30 条截断）；`hud_batches` 接入；
- [x] 单元测试通过；`cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-8：帧级 updateLights + HUD 消息 aging/同步 |
| 实现 | `multiplayer.rs`：`tick_level` 去掉 `update_lights`；`play.rs`：`remote_gui_messages`/`remote_last_handler_messages`、`sync_remote_gui_messages`（`tick_remote` 调用）、`PlayApp::update` 帧级 `update_lights`、`hud_batches` 消息接入 |
| 测试 | `mc-client --lib` **59/59**（+1 `play::remote_mesh_tests::remote_game_syncs_gui_messages_with_ticks`）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 4c 收尾（剩余为架构性差异，见 §4 与各卡） |
