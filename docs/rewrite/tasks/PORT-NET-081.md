---
id: PORT-NET-081
title: "阶段 3 接线：客户端 AddItemEntity / TakeItemEntity 处理（量化速度掉落物 + 本机拾取/背包满重掷 DropItem）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-081.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-009, PORT-NET-070, PORT-NET-080, PORT-WORLD-028, PORT-WORLD-030]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：

- `ClientSideNetworkHandler::handle(AddItemEntityPacket*)`（ClientSideNetworkHandler.cpp:332-343）：
  - `if (!level) return;`
  - `ItemEntity* entity = new ItemEntity(level, packet->x, packet->y, packet->z, ItemInstance(packet->itemId, packet->itemCount, packet->auxValue));`
  - `entity->xd = packet->xa(); entity->yd = packet->ya(); entity->zd = packet->za();`
  - `mpcast(level)->putEntity(packet->id, entity);`
- `ClientSideNetworkHandler::handle(TakeItemEntityPacket*)`（:345-373）：
  - `if (!level) return; Entity* e = level->getEntity(packet->itemId); if (!e) return;`
  - `ItemInstance item;`
  - `if (e->isItemEntity()) { item = ((ItemEntity*)e)->item; if (Entity* to = level->getEntity(packet->playerId)) particleEngine->add(TakeAnimationParticle(...)); }`
  - `else if (e->getEntityTypeId() == EntityTypes::IdArrow) item = ItemInstance(Item::arrow);`
  - `if (item.isNull()) return;`
  - `if (minecraft->player->entityId == packet->playerId && !minecraft->player->inventory->add(&item)) { DropItemPacket dropPacket(packet->playerId, item); minecraft->raknetInstance->send(dropPacket); }`
  - `level->playSound(e, "random.pop", 0.2f, 1.0f * 2.f);`

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| AddItemEntity：level 缺失 | `handle_add_item_entity(None, pkt, rng)` | 无动作（源 :334） | L1 |
| AddItemEntity：命中 | id=301, item_id=264, item_count=2, aux=5, x=1,y=65,z=2, xa=64, ya=32, za=-64 | 新增 1 个 ItemEntity：item=(264,2,5)、entity_id=301、pos=(1,65,2)、速度=(0.5,0.25,-0.5)（量化值/128）、throw_time=0 | L1 |
| TakeItemEntity：level 缺失 | — | 无动作（源 :346） | L1 |
| TakeItemEntity：item_id 未命中 | 无对应 ItemEntity | 无动作（源 :348-350） | L1 |
| TakeItemEntity：item null | ItemEntity.item = null | 早返回（源 :363-364）：不入包/不重掷 | L1 |
| TakeItemEntity：本机玩家 + 有空位 | `local_player_entity_id==Some(player_id)`、inventory.add 成功 | 物品进入背包（264×2）；不发送 DropItem；ItemEntity 保留（源 :367-372） | L1 |
| TakeItemEntity：本机玩家 + 背包满 | inventory.add 失败 | `sink.send(DropItemPacket{entity_id:player_id, drop_type:0, item})`（源 :369-370） | L1 |
| TakeItemEntity：非本机/本机未知 | `local_player_entity_id=None` 或 != player_id | 不入包/不重掷（差异：源解引用 minecraft->player） | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_add_item_entity` / `handle_take_item_entity` | Add 用 `event_random`；Take 用 `local_player_entity_id` + `sink` | L1 |
| 端到端 | 登录后 server 单播 AddItemEntity(301) + TakeItemEntity(301, player 50) | client 物品实体存在、速度=(0.5,0,-0.25)、背包含 264×2 aux=1 | L1 |

## 3. 源行为笔记

- `AddItemEntityPacket`（AddItemEntityPacket.h:10-72）：`id, itemId(short), itemCount(uchar), auxValue(short), x,y,z, xa/ya/za(signed char = 速度×128)`；访问器 `xa()/ya()/za()` 还原为 `v/128.0f`。
- `ItemEntity` 构造（ItemEntity.cpp:12-34）：`setSize(0.25,0.25)`、`heightOffset=bbHeight/2`、`setPos(x,y,z)`、随机 `yRot/xd/yd/zd/bobOffs`（`Mth::random()`）；随后 handler 用包内量化速度覆盖 `xd/yd/zd`。
- `TakeItemEntityPacket`（TakeItemEntityPacket.h:6-32）：`itemId, playerId`。
- `TakeItemEntity` handler（:345-373）：见 §1；`TakeAnimationParticle` 仅客户端粒子（STANDALONE_SERVER 外）；`level->playSound(e, "random.pop", 0.2f, 2.0f)` 经 LevelListener 播放本地音效；`inventory->add(&item)` 失败才重掷 `DropItemPacket(playerId, item)`（dropType 默认 0）。
- `Level::getEntity` 统一表（Level.cpp:1032-1045）；Rust `Level::get_entity_mut` 按 players→mobs→item_entities。
- `MultiPlayerLevel::putEntity(int id, Entity*)`：加入 chunk 实体段与 id 查找。

## 4. 映射设计

- `crates/mc-net/src/client_handler.rs`：
  - `handle_add_item_entity(&mut self, level: Option<&mut Level>, packet: &AddItemEntityPacket, random: &mut Random)`：
    - `level?`；`Entity::new(&level.counter)` → `ItemEntity::new_at(entity, x, y, z, ItemInstance::new(item_id, item_count, aux_value), random)`；置 `entity_id=id`、`xd/yd/zd = packet.xa()/ya()/za()`；`level.item_entities.push(...)`；
  - `handle_take_item_entity(&mut self, level: Option<&mut Level>, local_player_entity_id: Option<i32>, packet: &TakeItemEntityPacket, sink: &mut dyn PacketSink)`：
    - `level?`；在 `level.item_entities` 按 `packet.item_id` 查找 → 未命中 return；`item = item_entity.item`；`is_null` → return；
    - `local_player_entity_id == Some(packet.player_id)` 且 level.entities 中可定位该玩家 → `inventory.add(&mut item_for_add)`；失败 → `sink.send(Packet::DropItem(DropItemPacket{ entity_id: player_id, drop_type: 0, item }))`；
  - `ClientNetworkCallback` 实现 `handle_add_item_entity`（注入 `event_random`）与 `handle_take_item_entity`（注入 `local_player_entity_id` + sink）转发。
- 差异（登记）：
  1. `ItemEntity` 构造的 `Mth::random()` → Rust `ItemEntity::new_at` 经 `random` 参数注入（客户端回调复用 `event_random`，PORT-NET-070）；
  2. `putEntity`（chunk 实体段 + id 查找）→ Rust 仅 push 到 `level.item_entities`（`get_entity_mut` 已覆盖查找；`Level::spawn_item` 同惯例）；
  3. `TakeAnimationParticle` 粒子与客户端 `playSound`（headless 无音频后端）不建模；
  4. `EntityTypes::IdArrow` 分支：Rust Level 无 Arrow 实体（查找仅 item_entities）→ 不覆盖；
  5. `minecraft->player` 以 `local_player_entity_id` 表达；缺失时不执行入包/重掷（源无空指针守卫）；
  6. 命中 ItemEntity 后不删除该实体（源同；由服务端另行 RemoveEntity）；
  7. 源 `DropItemPacket(playerId, item)` 构造 dropType 默认 0 → Rust `drop_type: 0`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] AddItemEntity：level 缺失 / 命中创建（item/entity_id/pos/量化速度/throw_time）
- [x] TakeItemEntity：level 缺失 / item 未命中 / item null / 本机入包成功 / 本机背包满重掷 DropItem / 非本机或 local None
- [x] `ClientNetworkCallback` 两包转发（event_random 注入、local_player_entity_id + sink）
- [x] 端到端：登录后 server 单播 AddItemEntity + TakeItemEntity → client 物品实体与背包状态
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 AddItemEntity / TakeItemEntity |
| 测试 | `mc-net --lib` **248/248**（新增 3：`client_add_item_entity_spawns_item_with_quantized_velocity`、`client_take_item_entity_adds_or_drops_for_local_player`、`client_network_callback_forwards_add_and_take_item_entity`）；`raknet_instance_handlers` **29/29**（新增 `client_item_entity_add_and_take_after_login`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | AddItemEntity 先经 `new_at` 随机初始化速度再被 `xa()/ya()/za()`（`v/128`）覆盖；TakeItemEntity 仅在 `local_player_entity_id == packet.player_id` 时尝试 `inventory.add`，失败（背包满）才向 sink 发 `DropItemPacket{entity_id: player_id, drop_type: 0, item}`；ItemEntity 不因拾取被移除（源同）；`client_handler` 的 `event_random` 同时作为实体构造随机源。 |
| 后续 | PORT-NET-082：客户端其余处理器（AddPlayer/AddMob/AddEntity/Interact/Container*/StartGame 等）或服务端 Container/SignUpdate（待选） |