---
id: PORT-NET-082
title: "阶段 3 接线：客户端 AddMob / AddPlayer 处理（按类型 spawn + moveTo + entityData assignValues + 槽9携带物品 + joined 消息 + is_creative 注入）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-082.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-009, PORT-NET-066, PORT-NET-070, PORT-NET-081, PORT-WORLD-036, PORT-WORLD-039]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：

- `ClientSideNetworkHandler::handle(AddMobPacket*)`（ClientSideNetworkHandler.cpp:238-262）：
  - `if (!level) { LOGW; return; } if (!packet->type) { LOGE; return; } Mob* mob = MobFactory::CreateMob(packet->type, level); if (!mob) { LOGE unknown; return; }`
  - `mob->entityId = packet->entityId; mob->moveTo(packet->x, packet->y, packet->z, packet->yRot, packet->xRot);`
  - `mob->getEntityData()->assignValues(&packet->unpack); level->addEntity(mob);`
- `ClientSideNetworkHandler::handle(AddPlayerPacket*)`（:264-296）：
  - `if (!level) return;`
  - `Player* player = new RemotePlayer(level, minecraft->isCreativeMode()); minecraft->gameMode->initAbilities(player->abilities);`
  - `player->entityId = packet->entityId; level->addEntity(player); player->moveTo(x, y, z, yRot, xRot);`
  - `player->name = packet->name; player->owner = packet->owner; player->getEntityData()->assignValues(&packet->unpack);`
  - `int slot = MAX_SELECTION_SIZE; if (packet->carriedItemId == 0) player->inventory->clearSlot(slot); else { ItemInstance newItem(packet->carriedItemId, 1, packet->carriedItemAuxValue); player->inventory->replaceSlot(slot, &newItem); } player->inventory->moveToSelectedSlot(slot, true);`
  - `std::string message = packet->name + " joined the game"; minecraft->gui.addMessage(message);`

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| AddMob：level 缺失 | `handle_add_mob(None, pkt, rng)` | 无动作（源 :242-246） | L1 |
| AddMob：type==0 | type_=0 | 无动作（源 :247-250） | L1 |
| AddMob：未知/未移植类型 | type_=99 | 无动作（源 MobFactory 返回 null → LOGE return） | L1 |
| AddMob：zombie(32) 命中 | entity_id=201, x=7,y=65,z=8, x_rot=10,y_rot=20, unpack=[id1 Short 123] | mobs.push：entity_type=32、entity_id=201、pos=(7,65,8)、rot=(y_rot=20, x_rot=10)、entity_data[1]=123、health=12（Zombie maxHealth） | L1 |
| AddMob：类型分发 | spider(35) | 生成 Spider 行为数据（health=8） | L1 |
| AddPlayer：level 缺失 | `handle_add_player(None, ...)` | 无动作、不加入消息 | L1 |
| AddPlayer：命中（生存） | owner=77, name=Alex, entity_id=51, pos=(4,66,5), rot=(y=30,x=10), carried=264/aux3, unpack=[id16 Byte2] | entities.push Player：name=Alex、owner=77、entity_id=51、pos=(4,66,5)、rot=(30,10)、entity_data[16]=2、槽 9=`ItemInstance(264,1,3)` 且 selected 链接该槽、abilities 全 false；messages[0]="Alex joined the game" | L1 |
| AddPlayer：carriedItemId==0 | carried_item_id=0 | `clearSlot(9)` → 槽 9 空、get_selected None | L1 |
| AddPlayer：创造模式 | is_creative=true | `GameMode::init_abilities`：mayfly/instabuild/invulnerable=true（flying 未改） | L1 |
| 消息队列顺序 | 连续两个 AddPlayer | 新消息插入最前（messages[0] 为最新；Gui 队列规则 PORT-NET-066） | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_add_mob` / `handle_add_player` | level + event_random 注入；AddPlayer 注入 `is_creative` | L1 |
| 端到端 | 登录后 server 单播 AddMob(zombie 201) + AddPlayer(Alex 51) | client mobs.len=1（type 32/health 12/pos）；entities.len=1（Alex/owner 77/槽 9 264×1 aux3）；messages[0]="Alex joined the game" | L1 |

## 3. 源行为笔记

- `AddMobPacket`（AddMobPacket.h:11-76）：`entityId, type, x, y, z, yRot, xRot, entityData packAll`；`read` 存 `unpack` 列表（注意源 yRot 用 `degreesToChar(ry)`——PORT-NET-003 锁定）。
- `MobFactory::CreateMob(type, level)`：按 MobTypes 创建子类（Zombie/Pig/Skeleton/Spider/PigZombie/Cow/Chicken/Sheep 等）；未知类型返回 NULL（handler LOGE return）。
- `Mob::moveTo` → `Entity::moveTo`；`getEntityData()` 返回 `Mob::entityData`（Mob.h:204；Mob.cpp:70-71 define DATA_SHARED_FLAGS_ID/DATA_AIR_SUPPLY_ID），`assignValues(&unpack)` 按 id 写入已 define 项。
- `AddPlayerPacket`（AddPlayerPacket.h:12-110）：`owner(guid), name, entityId, x,y,z, yRot,xRot, carriedItemId(short), carriedItemAuxValue(short), entityData`；`read` 存 `unpack`。
- `RemotePlayer(level, isCreative)`：玩家子类（客户端远端）；`minecraft->gameMode->initAbilities(player->abilities)`（CreativeMode：mayfly/instabuild/invulnerable=true；SurvivalMode：全部 false）。
- `level->addEntity(player)`（MultiPlayerLevel：登记 chunk 实体/id 查找）先于 `moveTo`；随后 `name/owner/entityData`；槽 `MAX_SELECTION_SIZE(9)`：`carriedItemId==0` → `clearSlot(9)`，否则 `ItemInstance(carriedItemId, 1, aux)` → `replaceSlot(9)`；`moveToSelectedSlot(9, true)`；`gui.addMessage(name + " joined the game")`。

## 4. 映射设计

- `crates/mc-net/src/client_handler.rs`：
  - `handle_add_mob(&mut self, level: Option<&mut Level>, packet: &AddMobPacket, random: &mut Random)`：
    - `level?`；`type_==0` → return；match `packet.type_` → `kinds::spawn_zombie/pig/skeleton/spider/pig_zombie/cow/chicken/sheep(&level.counter, random)`（未知 → return）；`entity_id`、`move_to(x,y,z,y_rot,x_rot)`、`entity_data.assign_values(&unpack)`、`level.add_mob(mob)`；
  - `handle_add_player(&mut self, level: Option<&mut Level>, packet: &AddPlayerPacket, is_creative: bool, random: &mut Random)`：
    - `level?`；`Player::new(&level.counter, random, is_creative, level.shared_spawn_pos())`；`GameMode{creative:is_creative, immutable_world:false}.init_abilities(&mut player.abilities)`；`entity_id`；`level.add_player(player)`；再 `move_to(x,y,z,y_rot,x_rot)`、`name`、`owner`、`entity_data.assign_values(&unpack)`；槽 9 `clear_slot`/`replace_slot(ItemInstance(carried_id,1,aux))` → `move_to_selected_slot(9,true)`；`self.push_gui_message(format!("{} joined the game", packet.name))`；
  - `ClientNetworkCallback` 增 `pub is_creative: bool`（默认 false，对应源 `minecraft->isCreativeMode()`）；实现 `handle_add_mob` / `handle_add_player` 转发（`event_random`/`is_creative` 注入）。
- 差异（登记）：
  1. `MobFactory::CreateMob` 仅覆盖已移植 8 种子类（zombie/pig/skeleton/spider/pig_zombie/cow/chicken/sheep）；Creeper 等未移植类型返回 NULL（源 LOGE return 同分支）；`type==0` return；
  2. `getEntityData()->assignValues`：Rust Mob 仅 define DATA_SHARED_FLAGS_ID/DATA_AIR_SUPPLY_ID；`SynchedEntityData::set` 对未 define 的 id 忽略（PORT-NET-005 既有差异）；
  3. `level->addEntity(mob/player)` → Rust `Level::add_mob`（只 push mobs）/ `Level::add_player`（登记 chunk 实体段 + push）；chunk 实体段登记坐标取 spawn 时刻（源 putEntity 同序，随后 moveTo）；
  4. 客户端无 RemotePlayer/LocalPlayer 子类（统一 Player，既有差异）；`is_creative` 由回调字段注入；
  5. 日志 LOGI/LOGW/LOGE 不建模；
  6. `gui.addMessage(name + " joined the game")` → `push_gui_message`（源 Gui::addMessage 队列：插入最前、超 30 丢最旧；PORT-NET-066 既有）；
  7. `Player::new` 的 spawn_pos 取 `level.shared_spawn_pos()`，随后立即 `move_to` 到包坐标（源 RemotePlayer 构造后 moveTo 同序）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] AddMob：level 缺失 / type==0 / 未知类型 / zombie 命中（位置/旋转/entity_data/health）/ 另一类型分发（spider health=8）
- [x] AddPlayer：level 缺失 / 生存玩家全部字段（名称/owner/entity_id/pos/rot/entity_data/槽 9/abilities/消息）/ carriedItemId==0 清槽 / 创造模式 abilities
- [x] 消息队列顺序（新消息插入最前）
- [x] `ClientNetworkCallback` 两包转发（event_random + is_creative 注入）
- [x] 端到端：登录后 server 单播 AddMob + AddPlayer → client 创建 mob/player 与 joined 消息
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 AddMob / AddPlayer |
| 测试 | `mc-net --lib` **251/251**（新增 3：`client_add_mob_spawns_mob_by_type_and_assigns_data`、`client_add_player_creates_player_inventory_and_message`、`client_network_callback_forwards_add_mob_and_add_player`）；`raknet_instance_handlers` **30/30**（新增 `client_add_mob_and_player_after_login`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | AddPlayer 中 `Player::new` 的 abilities 默认全 false，随后 `GameMode::init_abilities` 才按 `is_creative` 置位（creative：mayfly/instabuild/invulnerable=true，flying 不改）；`level->addEntity(player)` 先于 `moveTo`（Rust add_player 按 spawn 坐标登记 chunk 实体段后再 move_to，与源同序）；槽 9 携带物品 count 固定 1；joined 消息经 `push_gui_message` 插入队首；AddMob 按 `packet.type_` 匹配 kinds spawn（type 0/未知 → return）；unpack 仅对已 define 的 synched id 生效。 |
| 后续 | PORT-NET-083：客户端其余处理器（AddEntity/Interact/Container*/StartGame/Explode 等）或服务端 Container/SignUpdate（待选） |