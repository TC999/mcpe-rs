---
id: PORT-NET-083
title: "阶段 3 收尾：剩余 17 个服务端/客户端处理器一次性接入（服务端 ContainerClose/ContainerSetSlot/SignUpdate；客户端 StartGame/AddEntity/AddPainting/RemovePlayer/Explode/TileEvent/Interact/UseItem/Container*/SignUpdate）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-083.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-009, PORT-NET-058, PORT-NET-080, PORT-NET-081, PORT-NET-082, PORT-WORLD-028, PORT-WORLD-036]
equivalence: L1
estimate: 1d
---

## 1. 目标

一次性补齐 `ServerSideNetworkHandler.cpp` 与 `ClientSideNetworkHandler.cpp` 中尚未移植的全部 `handle(*)` 处理器：

服务端（3）：
- `handle(ContainerClosePacket*)`（ServerSideNetworkHandler.cpp:592-600）
- `handle(ContainerSetSlotPacket*)`（:602-628）
- `handle(SignUpdatePacket*)`（:645-660）

客户端（14）：
- `handle(StartGamePacket*)`（ClientSideNetworkHandler.cpp:137-169）
- `handle(AddEntityPacket*)`（:188-230）
- `handle(AddPaintingPacket*)`（:231-237）
- `handle(RemovePlayerPacket*)`（:298-319）
- `handle(ExplodePacket*)`（:430-435）
- `handle(TileEventPacket*)`（:447-450）
- `handle(InteractPacket*)`（:708-723）
- `handle(UseItemPacket*)`（:784-786，空函数）
- `handle(ContainerOpenPacket*)`（:820-839）
- `handle(ContainerClosePacket*)`（:841-846）
- `handle(ContainerSetContentPacket*)`（:847-861）
- `handle(ContainerSetSlotPacket*)`（:863-874）
- `handle(ContainerSetDataPacket*)`（:876-883）
- `handle(SignUpdatePacket*)`（:892-907）

## 2. 行为规格

### 服务端

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| ContainerClose | level 缺失 / findPlayer 未命中 | no-op | L1 |
| ContainerClose | 命中玩家，local_player_entity_id 与之相同 | no-op（源跳过 minecraft->player） | L1 |
| ContainerClose | 命中玩家且非本机 | no-op（差异：ServerPlayer::doCloseContainer/containerMenu 未移植） | L1 |
| ContainerSetSlot | level 缺失 / findPlayer 未命中 | no-op | L1 |
| ContainerSetSlot | 命中玩家 | no-op（差异：containerMenu 未移植，等价于源 `containerMenu == NULL → LOGW return`） | L1 |
| SignUpdate | level 缺失 | **仍** `send_except(SignUpdate(pkt), source)`（源 :646 先于 level 判空） | L1 |
| SignUpdate | 有 level | `send_except(SignUpdate(pkt), source)`；messages 不改（差异：Level 无运行时 TileEntity） | L1 |

### 客户端

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| StartGame：level 缺失 | — | no-op（源 :139 LOGI 后即用 level；Rust 无 level 注入 → 返回） | L1 |
| StartGame：Survival(1) | seed=1234, entityId=50, pos=(4,66,5), my_guid=2002 | `level.is_client_side=true`；`level.seed=1234`；`generator_version` 不变（源用 StorageVersion）；新建 1 个 Player：owner=2002、entity_id=50、pos=(4,66,5)、x_rot=0（resetPos(false) 清零）、abilities 全 false | L1 |
| StartGame：Creative(2) | game_type=2 | `GameMode::init_abilities`：mayfly/instabuild/invulnerable=true；owner=my_guid | L1 |
| AddEntity：level 缺失 | — | no-op | L1 |
| AddEntity：未移植类型 | type=66(IdFallingTile) | no-op（差异：EntityFactory 的 TNT/Arrow/Egg/Snowball/Painting 未移植） | L1 |
| AddEntity：IdItemEntity(64) 无 movementData | data=0, pos=(1,65,2) | 新增 ItemEntity：entity_id、pos、速度清零（源默认构造语义）、item null | L1 |
| AddEntity：IdItemEntity 有 movementData | data=1, xd/yd/zd | `lerp_motion` → 速度=(xd,yd,zd) | L1 |
| AddPainting | level 缺失/存在 | no-op（差异：Painting 未移植） | L1 |
| RemovePlayer：level 缺失 | — | no-op | L1 |
| RemovePlayer：source == 本机玩家 owner | source=2002、local=本机 owner=2002 | 不处理（源 :299） | L1 |
| RemovePlayer：按 entityId 命中 | owner 不匹配也按 id 命中（源 findPlayer id 优先） | `really_remove_if_player=true` + `level.remove_entity` → 从 entities(+chunk 段) 移除 | L1 |
| RemovePlayer：entityId=-1 / 未命中 | owner 命中 | 按 owner 回退查找并移除 | L1 |
| Explode | level 缺失/存在 | no-op（差异：Explosion 未移植） | L1 |
| TileEvent | level 缺失/存在 | no-op（差异：Tile::triggerEvent/listeners 未移植） | L1 |
| Interact：level 缺失/src 非玩家/target 未命中 | — | no-op | L1 |
| Interact：Attack mob（noPvM=false） | src=玩家50、target=zombie201 | **不 swing**（源客户端无 swing）；mob health 不变、invulnerable_time=0（Mob::hurt isClientSide→false）；无广播 | L1 |
| Interact：Attack ItemEntity | target item301 | `Entity::hurt` 仅 markHurt（hurt_marked=true） | L1 |
| Interact：noPvM | no_pvm=true | mob 目标被守卫；item 目标不受 noPvM 影响仍 hurt | L1 |
| Interact：Interact action | action=INTERACT | no-op（差异：entity->interact / item->interactEnemy 未移植） | L1 |
| UseItem | 任意 | 空函数 no-op（源 :784-786 同） | L1 |
| ContainerOpen | level/local 缺失 | no-op 守卫；存在时 no-op（差异：containerMenu/GUI 未接入） | L1 |
| ContainerClose | 任意 | no-op（差异：containerMenu 未移植） | L1 |
| ContainerSetContent：local 缺失 / level 缺失 | — | no-op（差异：源仅用 minecraft->player 指针，Rust 需 level 定位） | L1 |
| ContainerSetContent：containerId==0 | items=[264×2, 265×7 aux3] | `inventory.base.set_item(9+i, Some(item))` → 槽 9=264×2、槽 10=265×7 aux3 | L1 |
| ContainerSetContent：containerId!=0 | — | no-op（差异：containerMenu 未移植） | L1 |
| ContainerSetSlot | local 缺失/存在 | no-op（差异：containerMenu 未移植；仅保留 minecraft->player 守卫语义） | L1 |
| ContainerSetData | local 缺失/存在 | no-op（差异：containerMenu 未移植） | L1 |
| SignUpdate | level 缺失/存在 | no-op（差异：Level 无运行时 TileEntity 存储） | L1 |
| 适配器转发 | `ClientNetworkCallback` 14 个新转发 | `my_guid`/`event_random`/`is_creative`/`local_player_entity_id`/`sink` 注入；服务端 3 个转发 | L1 |
| 端到端 | 登录后 server 单播 StartGame(42, Survival, entityId=50)，再单播 RemovePlayer(50, owner=2002) | client 创建本机玩家（owner=2002/pos=(4,66,5)/is_client_side/seed=42），随后从 players 移除 | L1 |

## 3. 源行为笔记

- Server ContainerClose（:592-600）：`if (!level) return; p = findPlayer(level, &source); if (!p) return; if (p != minecraft->player) ((ServerPlayer*)p)->doCloseContainer();`
- Server ContainerSetSlot（:602-628）：`p->containerMenu == NULL → LOGW return; containerId mismatch → LOGW return; FURNACE/CONTAINER → containerMenu->setSlot(packet->slot, &packet->item)`。
- Server SignUpdate（:645-660）：`redistributePacket(packet, source); if (!level) return; te = getTileEntity(x,y,z); if (isType(te,Sign)) { if (editable) for i: messages[i]=lines[i]; }`。
- Client StartGame（:137-169）：`MultiPlayerLevel`（TempLevelId/storageSource->deleteLevel/selectLevel/LevelSettings(levelSeed, validateGameType(gameType))/StorageVersion）；`level->isClientSide=true`；`isCreative=(gameType==Creative)`；`LocalPlayer`；`player->owner=rakPeer->GetMyGUID(); entityId=packet->entityId; moveTo(x,y,z, player->yRot, player->xRot)`；`minecraft->setLevel(level, msg, player)`（Minecraft.cpp:269-312：forceInsertPlayer 分支 `player->resetPos(false)`，不调用 addEntity；setIsCreativeMode → initAbilities）；`#ifdef RPI` Creative 检查。
- Client AddEntity（:188-230）：`EntityFactory::CreateEntity`（EntityFactory.cpp:12-24：IdItemEntity/IdFallingTile/IdPrimedTnt/IdArrow/IdThrownEgg/IdSnowball/IdPainting）；`entityId`、`setPos`；switch type（IdFallingTile tile/data；IdArrow ownerId）；`hasMovementData() → lerpMotion`；`putEntity`。
- Client AddPainting（:231-237）：`new Painting(level, xTile,yTile,zTile,dir,motive)` + putEntity。
- Client RemovePlayer（:298-319）：`if (!level || source == minecraft->player->owner) return; if (Player* p = findPlayer(level, entityId, &owner)) { p->reallyRemoveIfPlayer=true; level->removeEntity(p); }`；`findPlayer`（NetEventCallback.cpp:43-50）：entityId != -1 按 id 优先，再按 source。
- Client Explode（:430-435）：`Explosion(level,NULL,x,y,z,r); toBlow insert; finalizeExplosion();`。
- Client TileEvent（:447-450）：`level->tileEvent(x,y,z,b0,b1)`（Level.cpp:974-981：`Tile::triggerEvent`（EntityTile→TileEntity::triggerEvent，如 ChestTileEntity open_count）+ listeners）。
- Client Interact（:708-723）：`if (src && entity && src->isPlayer()) { if Attack: gameMode->attack(player,entity); if Interact: gameMode->interact(player,entity); }`（无 swing、无 redistribute）；`GameMode::attack`（GameMode.cpp:39-45）noPvP/noPvM 守卫 → `Player::attack`（Player.cpp:719-732）；`GameMode::interact` → `Player::interact`（:696-706）。
- Client UseItem（:784-786）：空函数体。
- Client ContainerOpen（:820-839）：`if (!level || !minecraft || !minecraft->player) return; type==FURNACE → FurnaceTileEntity(clientSideOnly) + openFurnace + containerId; type==CONTAINER → ChestTileEntity + openContainer + containerId`。
- Client ContainerClose（:841-846）：`if (minecraft && player && player->containerMenu) player->closeContainer();`
- Client ContainerSetContent（:847-861）：`if (!minecraft || !player) return; if (containerId == 0) for i: inventory->setItem(MAX_SELECTION_SIZE + i, &items[i]); else if (containerMenu && containerId match) for i: containerMenu->setSlot(i, &items[i]);`（FillingContainer::setItem :178-188）。
- Client ContainerSetSlot（:863-874）：`if (!player || !containerMenu || containerMenu->containerId != packet->containerId) return; containerMenu->setSlot(packet->slot, &packet->item);`
- Client ContainerSetData（:876-883）：`if (player && containerMenu && containerMenu->containerId == packet->containerId) containerMenu->setData(id, value);`
- Client SignUpdate（:892-907）：`if (!level) return; te = getTileEntity(x,y,z); if (Sign && editable) for i: messages[i]=lines[i];`
- `Minecraft::setLevel`（Minecraft.cpp:269-312）：`forceInsertPlayer` 分支 `player->resetPos(false)`（:277-282；addEntity 被注释）；`setIsCreativeMode`（:1481-1498）：`if (player) gameMode->initAbilities(player->abilities)`。
- `EntityFactory::CreateEntity`（EntityFactory.cpp:12-24）与 `EntityTypes`（EntityTypes.h:24-32）：IdItemEntity=64、IdPrimedTnt=65、IdFallingTile=66、IdArrow=80、IdSnowball=81、IdThrownEgg=82、IdPainting=83。
- `GameType`（level_data.rs:20-25）：Default=0/Survival=1/Creative=2。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - `handle_container_close(level: Option<&Level>, source, packet, local_player_entity_id)`：level? → `get_player(level, source)`? → 非本机（`Some(id) != local_player_entity_id`）→ 差异 no-op；
  - `handle_container_set_slot(level: Option<&Level>, source, packet)`：level? → get_player? → 差异 no-op（containerMenu 未移植）；
  - `handle_sign_update(level: Option<&Level>, source, packet, sink)`：`sink.send_except(Packet::SignUpdate(packet.clone()), source)`（无条件）→ level? → 差异 no-op（Level 无运行时 TE）；
  - `ServerNetworkCallback` 三个转发（`as_deref` + `local_player_entity_id` / sink）。
- `crates/mc-net/src/client_handler.rs`：
  - `ClientNetworkCallback` 新增 `pub my_guid: u64`（默认 0，对应 `rakPeer->GetMyGUID()`）；
  - `handle_start_game(level, packet, my_guid, random)`：level? → `is_creative = game_type == GameType::Creative.as_int()` → `level.is_client_side=true`、`level.seed = packet.level_seed as i64` → `Player::new(&level.counter, random, is_creative, level.shared_spawn_pos())` → `GameMode{creative:is_creative, immutable_world:false}.init_abilities` → `owner=my_guid`、`entity_id`、`move_to(x,y,z, 构造 y_rot/x_rot)` → `player.reset_pos(level,false)` → `level.add_player(player)`；
  - `handle_add_entity(level, packet, random)`：level? → `type_ == 64` 才处理 → `ItemEntity::new_at(..., ItemInstance::null(), random)` → `entity_id`、`set_pos` → `has_movement_data` → `lerp_motion(xd,yd,zd)` 否则清零速度 → push `level.item_entities`；
  - `handle_add_painting(level, _packet)`：level? → 差异 no-op；
  - `handle_remove_player(level, source, local_player_entity_id, packet)`：level? → 找本机玩家比较 owner，source==owner → return → 查 id（`entity_id != -1`）否则/未命中回退 owner → `really_remove_if_player=true` + `level.remove_entity(eid)`；
  - `handle_explode` / `handle_tile_event` / `handle_add_painting` / `handle_sign_update`（客户端）：level? 后差异 no-op；
  - `handle_interact(level, packet, random)`：level? → src 在 players、target 按 players→mobs→item_entities → Attack：noPvP/noPvM 守卫 → `dmg=inventory.attack_damage()` → `dmg>0`：Player→`Player::hurt(..., &mut ClientSideMobLevel, random)`；Mob→`mob.hurt_base(..., &mut ClientSideMobLevel, ...)`；Item→`entity.hurt(dmg)` → 目标 mob && !instabuild → `item.hurt_enemy()` 写回 aux，count<=0 clear_slot(selected)；Interact → 差异 no-op；
  - `handle_use_item(_packet)`：空函数；
  - `handle_container_open(level, local_player_entity_id, _packet)`：守卫存在时差异 no-op；`handle_container_close(_packet)` 空；`handle_container_set_content(level, local_player_entity_id, packet)`：local? → level? → 定位本机玩家 → containerId==0 → `set_item(9+i, Some(item))`；else 差异 no-op；`handle_container_set_slot`/`handle_container_set_data`：守卫后差异 no-op；
  - `ClientNetworkCallback` 新增 14 个转发（`my_guid`/`event_random`/`local_player_entity_id`/`sink` 注入）。
- 差异（登记）：
  1. containerMenu / ServerPlayer::doCloseContainer / 客户端 GUI 屏幕未接入 mc-net：服务端 ContainerClose/ContainerSetSlot、客户端 ContainerOpen/Close/SetSlot/SetData 及 SetContent 的 `containerId!=0` 分支为差异 no-op（仅保留源判空守卫顺序）；
  2. Level 无运行时 TileEntity 存储（SignTileEntity 仅 storage 模型）：双端 SignUpdate 的 editable/messages 更新不生效（服务端 redistribute 仍执行）；
  3. Explosion 未移植（射线破坏/实体冲击/粒子音效）：客户端 Explode 仅 level 判空；
  4. Level::tileEvent（Tile::triggerEvent / listeners）未移植：客户端 TileEvent 仅 level 判空；
  5. Painting/FallingTile/PrimedTnt/Arrow/ThrownEgg/Snowball 实体未移植：AddEntity 仅支持 IdItemEntity(64)，其余类型 return；AddPainting 仅 level 判空；AddEntity 的 IdFallingTile/IdArrow data 分支与 `putEntity` chunk 实体段未覆盖；
  6. StartGame：LevelStorageSource/deleteLevel/selectLevel/MultiPlayerLevel 新建、`#ifdef RPI` 检查、Minecraft::setLevel 的渲染/线程/levelGenerated、`_isCreativeMode` 状态未建模（Level 注入 + `level.is_client_side/seed`；is_creative 由回调字段注入）；`entity->interact(this)`、`item->interactEnemy(mob)` 未移植 → 客户端 Interact 的 Interact action 无动作；
  7. 客户端 Interact 的 `entity->hurt`：Mob/Player 在客户端因 `isClientSide` 早退（Rust 经 ClientSideMobLevel 复现），ItemEntity 基类 `Entity::hurt` 仅 markHurt（Rust 同）；`player->attack` 的 `item.hurtEnemy` 写回与清槽按源保留；
  8. `findPlayer` 分表：RemovePlayer 在 `level.entities`（players 表）按源规则（id 优先、再 owner）查找；统一 `entityIdLookup` 仍为分表（既有差异）；
  9. 源日志（LOGI/LOGW/LOGE、printf）不建模；
  10. 客户端 ContainerSetContent 的 `containerId==0` 分支在 Rust 需经 level 定位本机玩家（源直接用 minecraft->player 指针）→ level 缺失时 no-op（差异）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 服务端 ContainerClose / ContainerSetSlot：level/玩家守卫与本地玩家过滤、差异 no-op、回调转发
- [x] 服务端 SignUpdate：无条件 redistribute（含 level 缺失）、无运行时 TE 差异
- [x] 客户端 StartGame：is_client_side/seed、player 创建（owner/entity_id/pos/abilities；Survival 与 Creative）
- [x] 客户端 AddEntity：level 守卫、未移植类型 return、IdItemEntity（无 movementData 清零 / 有 movementData lerp_motion）
- [x] 客户端 AddPainting / Explode / TileEvent / UseItem / SignUpdate / ContainerOpen/Close/SetSlot/SetData：守卫与无副作用
- [x] 客户端 RemovePlayer：level 守卫、source==本机 owner 过滤、id 命中（owner 不匹配仍按 id）、owner 回退（entityId=-1 与未命中）
- [x] 客户端 Interact：level/src/target 守卫、Attack mob（不 swing/health 不变/invulnerable=0）、Attack ItemEntity（hurt_marked）、noPvM 仅守卫 mob、Interact action 无动作
- [x] 客户端 ContainerSetContent：local/level 守卫、containerId==0 写槽 9/10、containerId!=0 no-op
- [x] 回调转发：服务端 3 + 客户端 14 个新转发
- [x] 端到端：登录后 StartGame → 创建本机玩家；RemovePlayer → 从 players 移除
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：剩余 17 个服务端/客户端处理器（3 + 14）一次性接入 |
| 测试 | `mc-net --lib` **260/260**（新增 9：`client_start_game_creates_local_player_and_configures_level`、`client_add_entity_supports_item_entity_and_skips_unported_types`、`client_remove_player_filters_local_owner_and_removes_by_id_or_owner`、`client_interact_attack_marks_item_and_skips_client_mob_hurt`、`client_container_set_content_sets_local_inventory_slots`、`client_noop_handlers_guard_without_side_effects`、`client_network_callback_forwards_remaining_handlers`、`server_container_handlers_guard_and_sign_update_redistributes`、`server_network_callback_forwards_container_and_sign_update`）；`raknet_instance_handlers` **31/31**（新增 `client_start_game_and_remove_player_after_login`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 服务端 SignUpdate 的 `redistributePacket` 在 `if (!level) return;` **之前**，level 缺失仍转发；(2) 客户端 StartGame：`player->moveTo(x,y,z, player->yRot, player->xRot)` 使用构造时随机旋转，随后 `setLevel` 的 `forceInsertPlayer` 分支 `resetPos(false)`（x_rot 清零、无 addEntity 调用）；`isCreative=(gameType==Creative)`；`setIsCreativeMode` 再 `initAbilities`；(3) EntityFactory 7 种中仅 IdItemEntity(64) 有 Rust 模型；IdFallingTile 的 `data()` 解码为 `int data = -packet->data(); tile=data&0xff; data=data>>16`（未移植）；(4) RemovePlayer 的 `findPlayer` id 优先、再 owner；`source == minecraft->player->owner` 过滤本机 owner；(5) 客户端 Interact 无 swing/无 redistribute，且 mob/player hurt 在客户端早退——只有 ItemEntity 基类 hurt 会 markHurt；item.hurtEnemy 仍执行；(6) ContainerSetContent 的 containerId==0 分支不经 containerMenu，直接 setItem(9+i)。 |
| 后续 | PORT-NET-084：阶段 3 差异收敛（Explosion、Level 运行时 TileEntity/Sign、ContainerMenu/GUI 接入、Painting/FallingTile/Arrow 等实体、StartGame 平台层）或 ADR-002 阶段 4（待定） |