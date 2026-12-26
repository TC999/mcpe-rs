---
id: PORT-NET-099
title: "阶段 3 差异收敛：服务端 AddItemEntity 广播接线（掉落物 entityAdded + 速度量化回写）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-099.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-092, PORT-NET-095, PORT-NET-096, PORT-NET-098]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-095/096 登记的差异：「`AddItemEntity` 的 entityAdded 广播仍为既有差异（掉落仅落盘，无 AddItemEntity 广播）」。
源 `Entity::spawnAtLocation` / `Player::drop` / `Tile::popResource` → `level->addEntity(ItemEntity)` →
`ServerSideNetworkHandler::entityAdded` → `getAddPacketFromEntity`（ItemEntity 分支 `:65-68` 速度量化回写）→
`raknetInstance->send(AddItemEntityPacket)`（`send_all`）。

源路径：
- `ServerSideNetworkHandler::getAddPacketFromEntity`（:54-92）：ItemEntity → `AddItemEntityPacket(entity)` +
  `entity->xd = packet->xa(); entity->yd = packet->ya(); entity->zd = packet->za();`（:65-68）；
- `ServerSideNetworkHandler::entityAdded`（:93-105）：`getAddPacketFromEntity` 后 `raknetInstance->send(packet)`；
- `Entity::spawnAtLocation` / `Level::addEntity`（ItemEntity 分支）、`Player::drop`（Player.cpp:338-350）、
  `Tile::popResource`（Tile.cpp:473-490）；
- `ServerSideNetworkHandler` 动作处理函数：`handle(RemoveBlockPacket*)`、`handle(InteractPacket*)`、
  `handle(EntityEventPacket*)`、`handle(SetHealthPacket*)`、`handle(DropItemPacket*)`、`handle(SendInventoryPacket*)`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 破坏方块掉落 | 生存模式破坏泥土（item_destroy） | sink.all = `[UpdateBlock, AddItemEntity]`；AddItemEntity 的 id/item_id/count/aux 与实体一致；实体速度 == 包的 `xa/ya/za`（量化回写） | L1 |
| 创造模式破坏 | is_creative=true | 无玩家掉落（playerDestroy 跳过）→ 无 AddItemEntity；仍 UpdateBlock | L1 |
| 玩家丢弃 | `DropItemPacket` (drop_type=1, item 264×2) | 生成 ItemEntity + `AddItemEntityPacket`（send_all）；`yd` 回写为 25/128=0.1953125 | L1 |
| 背包 ExtraDrop | `SendInventoryPacket EXTRA_DROP` | 掉落物品逐个 AddItemEntity；速度量化回写 | L1 |
| 羊剪毛 | Interact SHEEP + shears | 生成的每个 cloth 都发 AddItemEntity（`item_id=35,count=1`），在 Interact 转发之前 | L1 |
| 击杀掉落 | Pig health=1 + ATTACK | 掉 319×1（throw_time=10）+ AddItemEntity（319）；Interact 仍转发 | L1 |
| set_health / entity_event 掉落 | 致死/事件掉落 | 落盘 + AddItemEntity 广播 | L1 |
| 爆炸 / tick seam | 击杀 mob/方块掉落 | AddItemEntity 在 AddEntity(wasExploded TNT) 与 ExplodePacket 之前 | L1 |

## 3. 源行为笔记

- `getAddPacketFromEntity`（ServerSideNetworkHandler.cpp:54-72）：
  `if (entity->isItemEntity()) { AddItemEntityPacket* packet = new AddItemEntityPacket((ItemEntity*)entity);
  entity->xd = packet->xa(); entity->yd = packet->ya(); entity->zd = packet->za(); return packet; }`；
  访问器：`xa() = _xa / 128.0f`（`AddItemEntityPacket.h`）；
- `entityAdded`（:93-105）：`packet = getAddPacketFromEntity(entity, minecraftHasPlayer)`；`raknetInstance->send(packet)`（广播、不排除任何玩家）；
- `Entity::spawnAtLocation`：`ie = new ItemEntity(level,x,y,z,item); ie->throwTime = 10; level->addEntity(ie); return ie;`；
- `Player::drop`（Player.cpp:338-350）：生成 `ItemEntity`、`throwTime = 20`/40、初速度；经 `addEntity` 广播；
- `Tile::popResource`（Tile.cpp:473-490）：生成 `ItemEntity` 并 `addEntity`。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - 新增 `announce_new_item_entities(&self, level: &mut Level, before: usize, sink)`：遍历 `level.item_entities[before..]`；
    `AddItemEntityPacket::from_item_entity(&entity)` → 将 `entity.xd/yd/zd` 回写为 `packet.xa()/ya()/za()`（源 :65-68）→ `sink.send_all(Packet::AddItemEntity(packet))`；
  - 接入点（均在动作前记录 `before = level.item_entities.len()`）：
    - `explode` / `tick_entities`：mob/方块掉落落盘后、AddEntity(TNT)/RemoveEntity/ExplodePacket 广播之前；
    - `handle_remove_block`：`player_destroy` 后、`tile_tnt::destroy` 之前（源 playerDestroy→addEntity 先于 destroy）；
    - `handle_interact`：ATTACK/INTERACT 动作完成后、`send_except(Interact)` 转发之前（击杀掉落/剪毛掉落）；
    - `handle_set_health`、`handle_entity_event`（player/mob 两支）；
    - `handle_send_inventory`（`EXTRA_DROP` 分支；函数新增 `sink` 参数）与 `handle_drop_item`（新增 `sink` 参数）；NetworkCallback 同步传 `&mut *self.sink`；
  - `on_ready_client_generation` 已在加入玩家时对既有 item_entities 做同样的速度量化回写，无需改动；
- `crates/mc-net/tests/raknet_instance_handlers.rs`：e2e 丢弃物品的 `yd` 期望由 0.2 改为量化值 0.1953125（源 :65-68 回写）；
- 更新受影响的既有单测期望：`handle_remove_block_swings_sets_air_broadcasts_and_drops`（+AddItemEntity 并断言量化回写）、
  `server_network_callback_forwards_remove_block`（3 包顺序 UpdateBlock/AddItemEntity/UpdateBlock）、
  `handle_drop_item_drops_thrown_item_for_player` 与 `handle_send_inventory_replaces_and_drops_extra`（yd 量化）、
  `handle_interact_shears_sheep_with_shears_and_forwards`（剪毛掉落 AddItemEntity）；
- 新增单测：`handle_drop_item_broadcasts_add_item_entity_with_speed_writeback`、`handle_interact_kill_drop_broadcasts_add_item_entity`。

差异登记：
1. 击杀掉落相对 DEATH 事件的顺序：源 `Mob::die` 先 `dropDeathLoot()`（→ addEntity → AddItemEntity 广播）再 `broadcastEntityEvent(DEATH)`；
   Rust `ServerMobLevel` 在 hurt/die 内即时广播 HURT/DEATH，handler 在返回后落盘并 announce → 顺序为 EntityEvent 先、AddItemEntity 后（顺序差异）；
2. `explode`/`tick_entities` 中掉落的内部顺序：源 mob hurt 掉落（explode 内）先于方块掉落（finalize popResource）；
   Rust `Level::explode` 先 finalize（方块掉落直接入 `item_entities`）、handler 后落盘 mob 掉落，announce 按 item_entities 序发出 → 两类掉落之间顺序可能不同；相对 AddEntity(TNT)/ExplodePacket 的前置关系与源一致；
3. `AddMob`（AddMobPacket）仍无广播接线：服务端 mob 自然刷怪（`MobSpawner`/服务端主循环）未接线，handler 中无新增 mob 动作 → 登记；
4. `handle_send_inventory` / `handle_drop_item` 公共签名新增 `sink: &mut dyn ServerPacketSink`（mc-net 单 crate 公共 API 变更，符合规则）；
5. `handle_interact` 的掉落 AddItemEntity 在 `send_except(Interact)` 之前（源 spawn 在 player->interact/hurt 内、转发在 handler 末尾 → 一致）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 掉落物经 `entityAdded` 广播 `AddItemEntityPacket`（字段与实体一致、`send_all`）；
- [x] `getAddPacketFromEntity` 的速度量化回写（`xd/yd/zd = packet.xa()/ya()/za()`）；
- [x] 破坏方块 / 丢弃 / 背包 ExtraDrop / 羊剪毛 / 击杀掉落 / 爆炸 / tick seam / set_health / entity_event 路径接线；
- [x] 测试与 e2e 更新；fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：服务端掉落物 AddItemEntity 广播 + 速度量化回写全路径接线 |
| 测试 | `mc-net --lib` **279/279**（新增 `handle_drop_item_broadcasts_add_item_entity_with_speed_writeback`、`handle_interact_kill_drop_broadcasts_add_item_entity`；更新 5 处既有期望为包含 AddItemEntity/量化速度）；`raknet_instance_handlers` **35/35**（e2e 速度量化期望）；`golden_level` 29/29、`golden_mob` 22/22、`golden_kinds` 37/37、`golden_item_entity` 16/16、`golden_tile_drop` 10/10、`golden_tnt` 8/8、`golden_explosion` 11/11、`golden_heavy_tile` 9/9；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源 `getAddPacketFromEntity` 的 ItemEntity 分支在构造 `AddItemEntityPacket` 后会**回写实体的量化速度**（`xd=packet->xa()` 等），导致服务端物品初速度被 1/128 量化截断（0.2→0.1953125），这是可观测的源行为而非误差；(2) `AddItemEntityPacket` 经 `send_all` 广播、`RemoveEntity/Explode` 经 `send_all`、`RemovePlayer` 经 `send_except(server_guid)`——通道不同，测试断言需区分 `sink.all` / `sink.except`；(3) 击杀掉落在 `Mob::die` 内先于 DEATH 实体事件发出（Rust 顺序差异登记）；(4) 羊剪毛掉落经 `Level::spawn_item` 直接入表，需按 `before..` 差量补播；(5) `handle_send_inventory`/`handle_drop_item` 需 sink 参数才能广播，Callback 传 `&mut *self.sink`。 |
| 后续 | PORT-NET-100：继续差异收敛（Tile::use：床/箱子/工作台/门；流体 onPlace；ContainerMenu/GUI；未移植实体 Arrow/Egg/Snowball/Painting；StartGame 平台层；Creeper/BedTile 调用方；服务端 AddMob/刷怪接线；mc-client ore/hoe 常量与 golden 差异专项）或 ADR-002 阶段 4 |