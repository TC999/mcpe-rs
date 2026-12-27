---
id: PORT-NET-127
title: "ADR-002 阶段 4c 后续-10：客户端 Swing/AnimatePacket（LocalPlayer::swing + 鼠标点击触发）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/tests/multiplayer_loopback.rs
  - docs/rewrite/tasks/PORT-NET-127.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-126]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（PORT-NET-123 §4 差异 3）

源 `LocalPlayer::swing`（LocalPlayer.cpp:388-397）：`super::swing()` 后 `if (swingTime == -1)` 发
`AnimatePacket(Swing)`（UNRELIABLE/MEDIUM）；触发点 `Minecraft.cpp:931-937`（左键命中方块）、`:1003-1005`（`useItemOn` 成功）。

## 1. 目标

1. `Game::swing_local()`：`self.player_mut().mob.swing()`（`Mob::swing` 设 `swing_time = -1`）；
   若 remote 且 `swing_time == -1` 且存在本地实体 id → `send_remote(Packet::Animate(AnimatePacket { action: SWING, entity_id }))`；单机只做动画不发包；
2. 触发点：
   - `Game::handle_input` 左键按下（`hit.is_some()`）→ `start_destroy()` 后 `swing_local()`（源 Minecraft.cpp:931-937）；
   - `Game::use_item_on` 本地放置成功（`placed == true`）→ `swing_local()`（源 Minecraft.cpp:1003-1005）；
3. 测试：`multiplayer_loopback` 的 `remote_game_sends_move_equipment_remove_and_use_item_packets` 追加左键点击 → 服务端记录到 `AnimatePacket{action:1, entity_id:50}`。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 左键 Swing | 命中方块 `hit=Some(...)`，`handle_input(MouseButton{0,true})` | `player.mob.swing_time == -1`；服务端收到 `AnimatePacket{action: AnimatePacket::SWING(1), entity_id: 50}` | L1 |
| 2 | 右键放置 Swing | `use_item_on` 本地 `placed == true` | 触发 `swing_local`（服务端收到 Animate(Swing)，单机只播动画） | L1 |
| 3 | 单机 | `remote == None` | `mob.swing_time == -1`（动画状态机），无任何包发送 | L1 |
| 4 | 无命中 | 左键按下但 `hit == None` | 不触发 swing（`swing_time` 不变） | L1 |

## 3. 源行为笔记

- `LocalPlayer::swing`（LocalPlayer.cpp:388-397）：`super::swing(); if (swingTime == -1) { AnimatePacket packet(AnimatePacket::Swing, this); packet.reliability = UNRELIABLE; packet.priority = MEDIUM_PRIORITY; minecraft->raknetInstance->send(packet); }`；
- `Minecraft::handleMouseAction`（Minecraft.cpp:931-937）：`down && hitResult.type==TILE && left && !indirectHit` → `continueDestroyBlock` + crack 粒子 + `player->swing()`；
- `Minecraft::handleBuildAction`（:953-1018）：REMOVE → `player->swing()`（:957）；`gameMode->useItemOn(...) == true` → `mayUse=false; player->swing()`（:1003-1005）；ATTACK/INTERACT（实体）→ swing + InteractPacket + GameMode::attack/interact（:967-980）；
- `AnimatePacket`（AnimatePacket.h:6-42）：`Swing = 1`，`action`（char）先、`entityId` 后；
- `Mob::swing`（Mob.cpp:1094-1099）：`if (!swinging || swingTime >= 3 || swingTime < 0) { swingTime = -1; swinging = true; }`（Rust `anim.rs:57-62` 已移植）。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：
  - import `AnimatePacket`；
  - `fn swing_local(&mut self)`：`self.player_mut().mob.swing();` → remote 且 `swing_time == -1` → `remote_entity_id()` → `send_remote(Packet::Animate(AnimatePacket { action: AnimatePacket::SWING, entity_id }))`；
  - `handle_input` MouseButton 0 按下：`start_destroy()` 后 `if self.hit.is_some() { self.swing_local(); }`；
  - `use_item_on`：`if placed { self.geometry_dirty = true; self.swing_local(); }`；
- 测试：`ServerState.animates: Vec<AnimatePacket>` + `handle_animate` 记录；现有 remote game 测试追加左键点击断言；
- 差异登记：
  1. 源 `AnimatePacket` 的 `reliability=UNRELIABLE`/`priority=MEDIUM_PRIORITY` 未建模：Rust `Packet` 载体无 per-packet 优先级/可靠性字段，`RakNetInstance::send` 统一 HIGH/RELIABLE（既有架构差异，登记）；
  2. 源 `handleBuildAction` 未命中（miss）时非创造 `missTime=10` 未建模（Rust 无 missTime；既有）；
  3. 实体攻击/交互路径（hitResult.type==ENTITY → `InteractPacket` + `GameMode::attack/interact` + swing）未建模：Rust 客户端无实体拾取/攻击路径；
  4. 左键按住期间源 `handleMouseAction` 可能多次触发 swing；Rust 仅在按下事件触发一次（输入事件模型差异；`swing_time` 动画状态机在 tick 中推进）；
  5. 其它 swing 调用点（Minecraft.cpp:957/969/1008 等平台/攻击分支）未建模；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Game::swing_local` 与源 `LocalPlayer::swing` 等价（`Mob::swing` + `swing_time == -1` 发包）；
- [x] 左键命中方块 / 右键放置成功触发，单机不发包；
- [x] 真实 UDP 集成测试断言 Animate(Swing) 包字段；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-10：客户端 Swing/AnimatePacket |
| 实现 | `play.rs`：`swing_local`（`Mob::swing` + `AnimatePacket(Swing)` 发包）；`handle_input` 左键命中触发、`use_item_on` 放置成功触发 |
| 测试 | `multiplayer_loopback` **12/12**（`remote_game_sends_move_equipment_remove_and_use_item_packets` 追加左键 Animate(Swing) 断言）；`mc-client --lib` 59/59；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、实体表、animateTick 等） |
