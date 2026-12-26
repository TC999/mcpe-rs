---
id: PORT-NET-123
title: "ADR-002 阶段 4c 后续-6：联机本地输入发包（MovePlayer/PlayerEquipment/RemoveBlock/UseItem + 会话 send_packet）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/multiplayer.rs
  - crates/mc-client/tests/multiplayer_loopback.rs
  - docs/rewrite/tasks/PORT-NET-123.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-122]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-122 §4 差异 1）

联机本地输入/预测已复用单机路径（PORT-NET-122），本卡补齐源客户端向服务端的动作发包：
`LocalPlayer::tick` 的 `MovePlayerPacket`/`PlayerEquipmentPacket`（LocalPlayer.cpp:117-142）、
`GameMode::destroyBlock` 的 `RemoveBlockPacket`（GameMode.cpp:79-82）、`GameMode::useItemOn` 的 `UseItemPacket`（:92-95）。

## 1. 目标

1. `MultiplayerSession::send_packet(packet)`：`instance.send(&packet, &mut peer)`（客户端单播 serverGuid；源 `raknetInstance->send(packet)`）；
2. `Game` 新增发送阈值状态（源 `Mob::sentX/sentY/sentZ/sentRotX/sentRotY` = 0 初值；`LocalPlayer::sentInventoryItemId/Data`）：
   `remote_sent_x/y/z/rot_x/rot_y`、`remote_sent_item_id/item_data`（`Game::new`/`Game::new_remote` 均置 0）；
3. `Game::send_remote_updates()`（`tick_remote` 内，`tick_level()` 之后，对应源 `LocalPlayer::tick` 在 `tickEntities` 内）：
   - 位置/旋转超阈值（`|dx|>0.1 || |dy|>0.01 || |dz|>0.1 || |drotX|>1 || |drotY|>1`）→ 发 `MovePlayerPacket { entity_id, x, y - heightOffset, z, x_rot, y_rot }` 并更新 sent（sentY 记录原 y，源 :123-127）；
   - 选中物品 id/aux 变化（`count > 0` 否则 0/0）→ 发 `PlayerEquipmentPacket { entity_id, item_id, item_aux_value }` 并更新 sent；
4. `RemoveBlockPacket`（源 `GameMode::destroyBlock`）：
   - 创造 `start_destroy` 的 `destroy_block` 成功 → 发送；失败不发送；
   - 生存 `tick_local_controls` 的 `survival_continue_destroy` 成功 → 发送；存活 `start_destroy` 的 `survival_continue_destroy` 返回 true 也发送；
   - 字段 `{ entity_id, x, z, y: y as u8 }`；
5. `UseItemPacket`（源 `GameMode::useItemOn`）：`use_item_on` 命中方块时**先**发包（早于本地 tile/item 早退；物品可为空）：
   `{ x, y, z, face, click_x/y/z: 0.5, entity_id, item_id, item_data, item }`；
6. 测试：`mc-client/tests/multiplayer_loopback.rs` 新增 `remote_game_sends_move_equipment_remove_and_use_item_packets`（真实 UDP + `Game::new_remote` + 记录型 TestServer）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | send_packet | 已连接会话 `send_packet(Packet::MovePlayer(...))` | 服务端真实 UDP 收到该包 | L1 |
| 2 | MovePlayer 首包 | StartGame 后（sent 初值 0；玩家 (4,66,5)）`tick_remote` | 服务端收到 `MovePlayer{entity_id:50,x:4,y:66-heightOffset,z:5,x_rot,y_rot}` | L1 |
| 3 | MovePlayer 阈值 | 位置/旋转不变再 tick | 不再发新包；变化超阈值才发（packet 字段 = 当前实体值） | L1 |
| 4 | PlayerEquipment | 选中槽物品变化为 id=1 aux=0 | 服务端收到 `PlayerEquipment{entity_id:50,item_id:1,item_aux_value:0}`；空槽 → 0/0 | L1 |
| 5 | RemoveBlock | 创造模式 `hit=(3,20,5,1)` → `start_destroy()` | 服务端收到 `RemoveBlock{entity_id:50,x:3,z:5,y:20}` | L1 |
| 6 | UseItem | 选中 id=1 物品，`hit=(1,20,1,1)` → `use_item_on()` | 服务端收到 `UseItem{x:1,y:20,z:1,face:1,entity_id:50,item_id:1,click 0.5×3}` | L1 |
| 7 | 单机不变 | `remote == None` 的 `Game::tick`/`start_destroy`/`use_item_on` | 无发包（send_remote no-op）；既有 s1_play/golden 全绿 | L1 |

## 3. 源行为笔记

- `LocalPlayer::tick`（LocalPlayer.cpp:95-142）：`if (minecraft->isOnline())`：
  - `|x-sentX|>.1 || |y-sentY|>.01 || |z-sentZ|>.1 || |sentRotX-xRot|>1 || |sentRotY-yRot|>1` → `MovePlayerPacket(entityId, x, y-heightOffset, z, xRot, yRot)` → send；`sentX=x; sentY=y; sentZ=z; sentRotX=xRot; sentRotY=yRot`；
  - 选中物品 `(item && count>0) ? id : 0` / aux 变化 → `PlayerEquipmentPacket(entityId, newItemId, newItemData)` → send；
- `LocalPlayer::_init`（:404-415）：`sentInventoryItemId/Data = inventory->getSelected()`（空 → 0）；`Mob.cpp:52-54` sentX/sentY/sentZ/sentRotX/sentRotY 构造 0；
- `GameMode::destroyBlock`（GameMode.cpp:71-84）：`level->setTile(x,y,z,0)` 成功且 `isOnline()` → `RemoveBlockPacket(minecraft->player, x, y, z)` → send；
- `GameMode::useItemOn`（:87-112）：`item = player->inventory->getSelected(); if (level->isClientSide) { UseItemPacket(x,y,z,face,item, player->entityId, clickX, clickY, clickZ); send; }`（click = hit - block 坐标；随后才 tile->use / item->useOn）；
- 未纳入（本卡差异）：`LocalPlayer::swing` 的 `AnimatePacket(Swing)`（:388-397）、`LocalPlayer::die` 的 `SendInventoryPacket`（:372-375）、`drop` 的 `DropItemPacket`（:450-454）、`causeFallDamage` 的 `SetHealthPacket`（:464-467）、`stopSleepInBed` 的 `PlayerActionPacket(STOP_SLEEPING)`（:488-492）、`LocalPlayer::container close` 的 `ContainerClosePacket`（:220-227）、`GameMode::useItem` 的 `UseItemPacket(item, entityId, aimDirection)`（:114-121，face=255 路径）、`GameMode::releaseUsingItem` 的 `PlayerActionPacket(RELEASE_USE_ITEM)`（:150-156）。

## 4. 映射设计

- `crates/mc-client/src/multiplayer.rs`：`MultiplayerSession::send_packet(&mut self, packet: Packet)` → `self.instance.send(&packet, &mut self.peer)`；
- `crates/mc-client/src/play.rs`：
  - `Game` 阈值字段 `remote_sent_*`（`Game::new`、`Game::new_remote` 置 0）；
  - `remote_entity_id()`、`send_remote(packet)`、`send_remove_block_at(x,y,z)`；
  - `send_remote_updates()`：取本地玩家实体（`local_player_entity_id`）→ 阈值判断 → push `MovePlayer`/`PlayerEquipment` → `session.send_packet`；
  - `tick_remote`：在 `tick_local_controls` + `tick_level` 后调用 `send_remote_updates()`；
  - `tick_local_controls` 生存破坏成功分支 + `start_destroy`（创造/生存成功）→ `send_remove_block_at`；
  - `use_item_on`：命中后先发 `UseItemPacket`（读取当前选中物品，null → 0/0/null；click 0.5），再走既有本地放置逻辑；
- 测试：`crates/mc-client/tests/multiplayer_loopback.rs`：`ServerState` 增加 `move_players/equipment/removed/use_items` 记录与 4 个回调；新增 `pump_game` 与 `remote_game_sends_move_equipment_remove_and_use_item_packets`；
- 差异登记：
  1. `UseItemPacket.click_x/y/z` 固定 0.5：源用命中点 `hit - block`（Rust `Game::hit` 仅 `(x,y,z,face)` 无命中点；本地放置亦用 0.5，自洽）；
  2. `GameMode::useItem`（`face == 255` 方向动作）未建模（Rust 无 aimDirection/使用物品路径）；
  3. `LocalPlayer::swing` 的 `AnimatePacket(Swing)` 未建模（Rust 客户端无 swing 触发点）；
  4. `SendInventory`/`DropItem`/`SetHealth`/`PlayerAction(STOP_SLEEPING)`/`ContainerClose`/`PlayerAction(RELEASE_USE_ITEM)` 未建模（Rust 客户端无对应交互/系统）；
  5. 发包时机在 `tick_level()` 之后（源 `LocalPlayer::tick` 位于 `tickEntities` 内；Rust `tick_entities` 不驱动 LocalPlayer tick，紧接其后等价）；
  6. 阈值状态持久化在 `Game`（源 Mob/LocalPlayer 字段）；StartGame 时 sent 位置不重置（源 Mob 构造 sentX=0 会发首包；sentInventory 初值 0 与源新 LocalPlayer 空背包一致）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `MultiplayerSession::send_packet` 与源客户端单播发送等价；
- [x] `MovePlayer`/`PlayerEquipment` 阈值与字段同源；`RemoveBlock`（创造/生存成功）与 `UseItem`（命中先发）同源；
- [x] 真实 UDP 集成测试断言 4 类包字段；单机既有测试无回归；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-6：联机本地输入发包（MovePlayer/PlayerEquipment/RemoveBlock/UseItem） |
| 实现 | `multiplayer.rs`：`MultiplayerSession::send_packet`；`play.rs`：`Game.remote_sent_*`、`remote_entity_id`/`send_remote`/`send_remove_block_at`/`send_remote_updates`（`tick_remote` 调用）、破坏与 `use_item_on` 发包 |
| 测试 | `multiplayer_loopback` **12/12**（+1 `remote_game_sends_move_equipment_remove_and_use_item_packets`：真实 UDP 记录并断言 MovePlayer/PlayerEquipment/RemoveBlock/UseItem）；`mc-client --lib` 58/58；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 联机差异收尾（Animate swing / 其它动作包 / UI 渲染等） |
