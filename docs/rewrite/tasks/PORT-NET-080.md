---
id: PORT-NET-080
title: "阶段 3 接线：客户端 PlayerEquipment / PlayerArmorEquipment / RemoveEntity + Level::removeEntity（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-080.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-009, PORT-NET-058, PORT-NET-078, PORT-WORLD-028, PORT-WORLD-036]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3 三个客户端处理器 + Level 支撑：

- `ClientSideNetworkHandler::handle(PlayerEquipmentPacket*)`（ClientSideNetworkHandler.cpp:653-688）：
  - `if (!level) return;`
  - `Entity* entity = level->getEntity(packet->entityId); if (!entity || !entity->isPlayer()) return;`
  - `Player* player = (Player*)entity; if (player->owner == rakPeer->GetMyGUID()) { printf(...); return; }`
  - `int slot = Inventory::MAX_SELECTION_SIZE(9); if (packet->itemId == 0) player->inventory->clearSlot(slot); else { ItemInstance newItem(packet->itemId, 63, packet->itemAuxValue); player->inventory->replaceSlot(slot, &newItem); } player->inventory->moveToSelectedSlot(slot, true);`
- `ClientSideNetworkHandler::handle(PlayerArmorEquipmentPacket*)`（:690-706）：level/getEntity/isPlayer/本机检查后 `packet->fillIn(player)`。
- `ClientSideNetworkHandler::handle(RemoveEntityPacket*)`（:321-330）：`if (!level) return; Entity* entity = level->getEntity(packet->entityId); LOGI(...); if (!entity) return; level->removeEntity(entity);`
- `Level::removeEntity(Entity*)`（Level.cpp:1067-1072）：`e->remove(); if (e->isPlayer() && e->reallyRemoveIfPlayer) Util::remove(players, (Player*)e);`

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| Equipment：level 缺失 | `handle_player_equipment(None, ...)` | 无动作（源 :655-656） | L1 |
| Equipment：entity 未命中 / 非玩家 | 未知 id / mob id 201 | 无动作（源 :658-660） | L1 |
| Equipment：本机玩家 | `local_player_entity_id == Some(packet.entity_id)` | 忽略（源 owner==GetMyGUID → printf return，日志不建模） | L1 |
| Equipment：远程玩家 itemId≠0 | entity_id=51、item_id=264、aux=3 | 槽 9 = `ItemInstance(264, 63, 3)`；`moveToSelectedSlot(9,true)` → `get_selected()` 返回该物品 | L1 |
| Equipment：远程玩家 itemId==0 | item_id=0 | `clearSlot(9)` → 槽 9 空、get_selected None | L1 |
| Armor：level 缺失/未命中/本机 | — | 无动作 | L1 |
| Armor：远程玩家 | head=54(feet=9, torso/legs=-1) | `fillIn`：head=310×1、torso/legs=NULL、feet=265×1 | L1 |
| RemoveEntity：level 缺失 | `handle_remove_entity(None, pkt)` | 无动作（源 :323） | L1 |
| RemoveEntity：未命中 | entity_id 不存在 | 无变化（源 :325-327） | L1 |
| RemoveEntity：mob / item | 命中 mobs / item_entities | `removed = true`（仍在列表；源 `e->remove()` 同；列表/区块清理待 tickEntities） | L1 |
| RemoveEntity：普通玩家 | really_remove_if_player=false | `removed = true`，仍在 entities 列表（源不 remove players） | L1 |
| RemoveEntity：really 玩家 | really_remove_if_player=true | 从 `level.entities` 移除；区块实体段条目即时移除（源下一 tickEntities，差异登记） | L1 |
| `Level::remove_entity` 未命中 | 任意 id | 返回 false | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_player_equipment/armor_equipment/remove_entity` | 转发（level + local_player_entity_id 注入） | L1 |
| 端到端 | 登录后 server 单播 PlayerEquipment(51,264,2)/PlayerArmorEquipment(51,head=54,...)/RemoveEntity(51 无,mob 201) | client 远端玩家槽 9=(264,63,2)、armor head=310、zombie removed=true | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(PlayerEquipmentPacket*)`（:653-688）：remote player 的可视装备：`slot = MAX_SELECTION_SIZE=9`；`itemId==0` → clearSlot(9)，否则 `ItemInstance(itemId, 63, aux)` → replaceSlot(9)；`moveToSelectedSlot(9, true)`（链接到 selected）。注意客户端远端物品 count **63**（服务端处理器为 128，PORT-NET-065）。
- `ClientSideNetworkHandler::handle(PlayerArmorEquipmentPacket*)`（:690-706）：`fillIn(player)`（head/torso/legs/feet 槽 0..3；s<0 → NULL，否则 `ItemInstance(s+256,1,0)`）。
- `ClientSideNetworkHandler::handle(RemoveEntityPacket*)`（:321-330）：`level->removeEntity(entity)`。
- `Level::removeEntity`（Level.cpp:1067-1072）：`e->remove()`（removed=true），仅 `isPlayer() && reallyRemoveIfPlayer` 时从 `players` 向量移除；chunk 实体段移除在后续 `tickEntities`（Level.cpp:1367-1377）。
- `Player::owner`（Player.h:179）与 `rakPeer->GetMyGUID()`（客户端自身 GUID）比较 → 本机玩家过滤。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：新增 `Level::remove_entity(&mut self, entity_id: i32) -> bool`：
  - 依次查 players(entities) / mobs / item_entities；置 `removed = true`；玩家且 `really_remove_if_player` → 从 `entities` 移除并同步 `chunk.entities.remove_entity(id, y_block(y))`（源下一 tickEntities 清理，差异登记）；返回是否找到。
- `crates/mc-net/src/client_handler.rs`：
  - `handle_player_equipment(level, local_player_entity_id, packet)`：level? → players 表定位（等价 `getEntity && isPlayer`）→ 本机过滤（`Some(packet.entity_id) == local_player_entity_id`）→ slot 9：itemId==0 → `inventory.base.clear_slot(9)` 否则 `replace_slot(9, Some(ItemInstance::new(item_id, 63, aux)))` → `move_to_selected_slot(9, true)`；
  - `handle_player_armor_equipment(level, local_player_entity_id, packet)`：同上守卫/local 过滤 → `packet.fill_in(&mut player)`；
  - `handle_remove_entity(level, packet)`：level? → `level.remove_entity(packet.entity_id)`；
  - `ClientNetworkCallback` 实现三个 trait 转发（`local_player_entity_id` 注入）。
- 差异（登记）：
  1. 源本机过滤 `player->owner == rakPeer->GetMyGUID()`（自身 GUID）→ Rust `Some(packet.entity_id) == local_player_entity_id`（本机玩家实体 id；PORT-NET-053 既有注入模式，`ClientNetworkCallback` 字段）；
  2. 源统一 `entityIdLookup` → Rust 仅 `level.entities`（players）查找（非玩家/未命中 → return）；
  3. 源 `printf`/`LOGI` 日志不建模；
  4. `Level::removeEntity` 的 chunk 实体段清理：源在下一 `tickEntities`（Level.cpp:1367-1377）→ Rust 即时移除（与 PORT-NET-058 on_disconnect 一致，差异登记）；
  5. 非玩家实体 `e->remove()` 后源列表/区块清理同样待 tickEntities；Rust 仅置 `removed = true`（保留在列表，同源即时状态）；
  6. 客户端 `itemId` 物品 count=63（源写死）；与 PORT-NET-065 服务端 handler 的 128 不同，各自按源保留。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 客户端 PlayerEquipment：level 缺失 / 未命中 / 非玩家 / 本机过滤 / 远程 itemId≠0（count=63）/ itemId==0 clearSlot / selected 链接
- [x] 客户端 PlayerArmorEquipment：level 缺失 / 未命中 / 本机过滤 / 远程 fillIn 四槽
- [x] 客户端 RemoveEntity：level 缺失 / 未命中 / mob、item removed / 普通玩家 removed 留在列表 / really 玩家移除 + 区块段移除
- [x] `Level::remove_entity` 返回值与三类实体行为
- [x] `ClientNetworkCallback` 三包转发（local_player_entity_id 注入）
- [x] 端到端：登录后 server 单播三包 → client 远端装备/护甲/移除
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 PlayerEquipment / PlayerArmorEquipment / RemoveEntity + Level::remove_entity |
| 测试 | `golden_level` **25/25**（新增 `level_remove_entity_marks_and_removes_really_remove_players`）；`mc-net --lib` **245/245**（新增 3：`client_player_equipment_and_armor_update_remote_player`、`client_remove_entity_marks_or_removes_entities`、`client_network_callback_forwards_equipment_and_remove_entity`）；`raknet_instance_handlers` **28/28**（新增 `client_equipment_and_remove_entity_after_login`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | 客户端装备处理器写槽 9 的远端物品 **count=63**（服务端 handler 为 128）；`moveToSelectedSlot(9,true)` 后 `get_selected()` 直接返回该物品；本机过滤在客户端以 `local_player_entity_id` 表达（源为 owner==GetMyGUID）；`Level::remove_entity` 对普通玩家只置 removed、对 `really_remove_if_player` 玩家才从 players 移除（Rust 同步清 chunk 实体段，源延后到 tickEntities）；`ItemEntity`/Mob 仅置 removed。 |
| 后续 | PORT-NET-081：服务端 ContainerClose/ContainerSetSlot/SignUpdate 或客户端其余处理器（Add*/StartGame/TakeItemEntity/Interact 等，待选） |