---
id: PORT-NET-078
title: "阶段 3 接线：服务端 PlayerAction 处理（RELEASE_USE_ITEM→releaseUsingItem/stopUsingItem；STOP_SLEEPING→stopSleepInBed）+ FLAG_USINGITEM（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-world/src/entity/player.rs
  - crates/mc-world/tests/golden_player.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-078.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-010, PORT-WORLD-033, PORT-WORLD-036, PORT-NET-077]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：`ServerSideNetworkHandler::handle(const RakNetGUID& source, PlayerActionPacket* packet)`（ServerSideNetworkHandler.cpp:541-556）：

- `if (!level) return;`
- `Entity* entity = level->getEntity(packet->entityId); if (entity && entity->isPlayer()) {`
  - `if (packet->action == PlayerActionPacket::RELEASE_USE_ITEM) { minecraft->gameMode->releaseUsingItem(player); return; }`
  - `else if (packet->action == PlayerActionPacket::STOP_SLEEPING) { player->stopSleepInBed(true, true, true); }`
- `}`

支撑移植：
- `GameMode::releaseUsingItem(Player*)`（GameMode.cpp:150-156；服务端分支仅 `player->releaseUsingItem()`）；
- `CreativeMode/CreatorMode::releaseUsingItem`（Carried item id/aux 保存与恢复，CreativeMode.cpp:61-71）；
- `Player::releaseUsingItem()`（Player.cpp:312-317）、`Player::stopUsingItem()`（:302-310）；
- `Mob::setSharedFlag`（Mob.cpp:1071-1078）→ `SynchedEntityData::clearFlag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM)`；
- `Player::stopSleepInBed(true,true,true)`（PORT-NET-077 已移植）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_player_action(None, pkt, creative)` | 无动作（源 :543） | L1 |
| entity 未命中 | entity_id 不存在 | 无动作（源 :545） | L1 |
| 非玩家实体 | Mob（zombie）entity_id | `isPlayer()` false → 无动作（源 :546） | L1 |
| RELEASE_USE_ITEM（生存） | 携带物品 id==use_item.id（aux 7）、use_item_duration=25、共享标志 FLAG_USINGITEM 置位 | `releaseUsingItem`：`stopUsingItem` → carried aux=use_item.aux(7)、`use_item` 置空、duration=0、`!isClientSide` 清共享标志 bit；不发任何包 | L1 |
| RELEASE_USE_ITEM（客户端侧标志位） | `is_client_side=true` | 不清理共享标志（源 `!level->isClientSide` 才 setSharedFlag(false)） | L1 |
| RELEASE_USE_ITEM（携带不同 id） | carried id 60 / use_item id 61 | 不写 carried aux；use_item 置空/duration=0 | L1 |
| RELEASE_USE_ITEM（创造模式） | carried id 60 aux5 / use_item id 61 | Creative 包装：oldItemId=60、oldAux=0（源 Entity::getAuxData()，Player 未覆写）→ release → carried 仍 60 → aux=0 | L1 |
| STOP_SLEEPING | 睡眠中玩家 + 床 + 石头地面 | `stopSleepInBed(true,true,true)`：forceful → `sleep_counter=0`；床 occupied 清、站位 (3.5, 65.72, 3.5)、`player_is_sleeping=false`、`all_players_sleeping=false`、respawn=(3,64,3)、entity_data 清睡眠位 | L1 |
| 其它 action | 0..=4 等 | 无动作（源只处理 5/6） | L1 |
| 适配器转发 | `ServerNetworkCallback::handle_player_action` | 调 handler（level + is_creative 注入） | L1 |
| 端到端 | 登录 + Ready 后 client 发 PlayerAction(STOP_SLEEPING=6, eid) | 服务端睡眠玩家被唤醒（sleepCounter=0、床 data=0、站位坐标） | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(PlayerActionPacket*)`（:541-556）：无 `source`/owner 校验；`LOGI("PlayerActionPacket\n")`；`getEntity(packet->entityId)` 且 `isPlayer()`；RELEASE_USE_ITEM(5) → `minecraft->gameMode->releaseUsingItem(player); return;`；STOP_SLEEPING(6) → `player->stopSleepInBed(true, true, true);`。
- `PlayerActionPacket`（PlayerActionPacket.h:6-60）：常量 START_DESTROY_BLOCK=0、ABORT=1、STOP_DESTROY=2、GET_UPDATED_BLOCK=3、DROP_ITEM=4、RELEASE_USE_ITEM=5、STOP_SLEEPING=6；字段 action,x,y,z,face,entityId。
- `GameMode::releaseUsingItem`（GameMode.cpp:150-156）：`if (minecraft->level->isClientSide) send PlayerActionPacket(RELEASE_USE_ITEM,...); player->releaseUsingItem();`（服务端分支不发送包）。
- `CreativeMode::releaseUsingItem`（CreativeMode.cpp:61-71）/ CreatorMode:98-109：`if(player->getCarriedItem()!=NULL){ oldItemId=carried.id; oldAux=player->getAuxData(); super; if(carried!=NULL && carried.id==oldItemId) carried.setAuxValue(oldAux);} else super;`；`getAuxData()` 源仅 Entity::getAuxData()=0（Player 未覆写）。
- `Player::releaseUsingItem`（Player.cpp:312-317）：`if(!useItem.isNull()) useItem.releaseUsing(level,this,useItemDuration); stopUsingItem();`；`ItemInstance::releaseUsing`（ItemInstance.cpp:267-269）→ `Item::releaseUsing` 虚调用（Item.h:376 默认空；仅 BowItem.h:25 覆写）。
- `Player::stopUsingItem`（Player.cpp:302-310）：`if(getCarriedItem()!=NULL && useItem.id==getCarriedItem()->id) getCarriedItem()->setAuxValue(useItem.getAuxValue()); useItem.setNull(); useItemDuration=0; if(!level->isClientSide) setSharedFlag(FLAG_USINGITEM,false);`。
- `Mob::setSharedFlag(flag,false)`（Mob.cpp:1071-1078）→ `entityData.clearFlag(DATA_SHARED_FLAGS_ID, flag)`；`SharedFlags.h:11 FLAG_USINGITEM = 4`、`DATA_SHARED_FLAGS_ID = 0`。
- `Player::stopSleepInBed(true,true,true)`（Player.cpp:135-166）：见 PORT-NET-077（forcefulWakeUp → sleepCounter=0）。

## 4. 映射设计

- `crates/mc-world/src/entity/mob.rs`：新增 `pub const FLAG_USINGITEM: i32 = 4;`（源 SharedFlags.h:11）。
- `crates/mc-world/src/entity/player.rs`：
  - `pub fn set_carried_aux_value(&mut self, aux: i32)`：`getCarriedItem()->setAuxValue` 的可变等价（selected → linked_slots → items 槽位写 aux）；
  - `pub fn stop_using_item(&mut self, is_client_side: bool)`：携带同 id 时恢复 aux → `use_item.set_null()` → `use_item_duration=0` → `!is_client_side` 时 `entity_data.clear_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM)`；
  - `pub fn release_using_item(&mut self, is_client_side: bool)`：`!use_item.is_null()` 分支（Item::releaseUsing 未移植，差异登记）→ `stop_using_item`。
- `crates/mc-net/src/server_handler.rs`：
  - `ServerSideNetworkHandler::handle_player_action(&mut self, level: Option<&mut Level>, packet: &PlayerActionPacket, is_creative: bool)`：
    - `level?`；在 `level.entities` 按 `entity_id` 定位（等价 `getEntity && isPlayer`）；
    - `action == RELEASE_USE_ITEM`：生存 → `release_using_item(level.is_client_side)`；创造 → 记 `old_item_id` 与 `old_aux=0`，release 后若 carried 仍同 id → `set_carried_aux_value(0)`；`return`；
    - `action == STOP_SLEEPING`：clone 玩家 → `stop_sleep_in_bed(level, true, true, true)` → 写回；
  - `ServerNetworkCallback` 实现 `NetEventCallback::handle_player_action` 转发（`level`/`is_creative` 注入）。
- 差异（登记）：
  1. 源忽略 `source`（无 owner 校验）；Rust 同（不校验 owner；日志 LOGI 不建模）；
  2. 源 `getEntity && isPlayer` 统一表 → Rust 仅 `level.entities`（players）按 entity_id 查找；
  3. `Item::releaseUsing`（BowItem 等物品特定行为）未移植；当前 Rust 无 `startUsingItem` 调用链，`use_item` 恒为空 → `!useItem.isNull()` 分支不可达；
  4. `stopSleepInBed` 内 `level->updateSleepingPlayerList()`（ServerLevel.cpp:12-28 名单汇总 + ALL_PLAYERS_SLEEPING 广播）未建模 → `update_level_list=true` 无效果（PORT-NET-077 登记）；
  5. 源 `GameMode::releaseUsingItem` 的客户端分支（发送 PlayerActionPacket）不在服务端 handler 路径（Rust handler 不持有 sink，不发送）；
  6. Creative `oldAux` 取源 `Entity::getAuxData()` 基类值 0（Player 未覆写）——因此创造模式 release 会把 carried aux 重置为 0（保留源行为）；
  7. `setSharedFlag` 经 `SynchedEntityData::clear_flag(DATA_SHARED_FLAGS_ID=0, FLAG_USINGITEM=4)` 实现（位索引 4 → 字节 bit4=16）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `handle_player_action` 覆盖 level 缺失 / 未命中 / 非玩家 / RELEASE_USE_ITEM（生存/创造/不同 id）/ STOP_SLEEPING / 其它 action
- [x] 生存 RELEASE_USE_ITEM：carried aux 恢复、use_item=null、duration=0、共享标志清位；无包
- [x] 创造 RELEASE_USE_ITEM：oldAux=0 恢复分支
- [x] 客户端侧标志位不清（is_client_side=true）
- [x] STOP_SLEEPING：forceful 唤醒（sleepCounter=0、床 data 清、站位、respawn）
- [x] `ServerNetworkCallback::handle_player_action` 转发（含 is_creative）
- [x] 端到端：client 发 PlayerAction(STOP_SLEEPING) → 服务端玩家唤醒
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 PlayerAction 处理 + Player releaseUsingItem/stopUsingItem + FLAG_USINGITEM |
| 测试 | `golden_player` **25/25**（新增 `player_release_and_stop_using_item`）；`mc-net --lib` **237/237**（新增 3：`handle_player_action_stop_sleeping_wakes_player`、`handle_player_action_release_use_item_restores_aux_and_flags`、`server_network_callback_forwards_player_action`）；`raknet_instance_handlers` **26/26**（新增 `server_player_action_stop_sleeping_after_login`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | `FLAG_USINGITEM=4` 同样是**位索引**（`clearFlag` 清 bit4 → 字节值 16）；`stopUsingItem` 仅当 carried id == `use_item.id` 才回写 carried aux，否则保留；创造模式 `oldAux = Entity::getAuxData() = 0`（Player 未覆写），所以 Creative/Creator release 把 carried aux 重置为 0；ServerSide handler 完全忽略 `source` 且 RELEASE_USE_ITEM 早返回（不执行 stopSleep）；本卡无任何网络输出。 |
| 后续 | PORT-NET-079：服务端 Interact 或 UseItem / SendInventory / DropItem（待选） |