---
id: PORT-NET-092
title: "阶段 3 差异收敛：PrimedTnt 网络接线（服务端 entityAdded/entityRemoved + AddEntityPacket(65) 广播 + 客户端 handle_add_entity IdPrimedTnt）+ TNT use 补 tileChanged 广播"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-092.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-091, PORT-NET-089, PORT-NET-056]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-091 登记的差异：「TntTile::destroy/wasExploded 的 `level->addEntity(primed) → entityAdded → AddEntityPacket(type 65)`
广播与客户端 `handle_add_entity` IdPrimedTnt 未接线」；并补齐 TNT `use` 的 `setTile → tileChanged → UpdateBlockPacket` 广播（091 漏），
以及源 `entityAdded`/`entityRemoved` 的广播语义。

源路径：
- `ServerSideNetworkHandler::getAddPacketFromEntity`（ServerSideNetworkHandler.cpp:54-92）通用分支 + `entityAdded`（:93-105）+ `entityRemoved`（:107-117）；
- `AddEntityPacket(const Entity* e, int data = 0)`（AddEntityPacket.h:16-27）：`entityId`/`type=e->getEntityTypeId()`/`x,y,z`/`_data=data`；`hasMovementData()`（`_data > 0`）才写速度；
- `EntityFactory::CreateEntity`（EntityFactory.cpp:12-24）：`IdPrimedTnt → new PrimedTnt(level)`；
- `ClientSideNetworkHandler::handle(AddEntityPacket*)`（ClientSideNetworkHandler.cpp:188-230）：`CreateEntity` → `entityId`/`setPos` → `hasMovementData → lerpMotion` → `putEntity`；
- `ClientSideNetworkHandler::handle(RemoveEntityPacket*)`（:321-330）→ `level->removeEntity`（已有）；
- `ServerSideNetworkHandler::handle(UseItemPacket*)`（:500-512）：`if (t && t->use(...)) return;`（use 内 setTile 触发 tileChanged 广播）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `get_add_packet_from_entity` PrimedTnt | PrimedTnt e（entity_id=910、(2.5,64.5,3.5)） | `Packet::AddEntity{entity_id, type_=65, x,y,z, data=0, xd/yd/zd=0}`（`getAuxData()` 0 → 无 movement data） | L1 |
| `entity_added` 非 Mob | PrimedTnt + minecraft_has_player=false | `send_all(AddEntityPacket)`；`except` 空 | L1 |
| `entity_added` Mob | zombie + minecraft_has_player=true | `send_except(AddMobPacket, server_guid)` | L1 |
| `entity_removed` 非玩家 | PrimedTnt | `send_except(RemoveEntityPacket{entity_id}, server_guid)` | L1 |
| `entity_removed` 玩家 | Player(entity_id=77, owner=2002) | `send_except(RemovePlayerPacket{77,2002}, server_guid)` | L1 |
| 服务端 TNT use | 手持打火石对 TNT 方块 UseItem | 先 `AddEntityPacket(65)`（entityAdded），后 `UpdateBlockPacket(x,y,z,0,0)`（setTile→tileChanged） | L1 |
| 服务端 RemoveBlock TNT | data=1 | UpdateBlock 后 `AddEntityPacket(65)`；data=0 → 不广播 AddEntity | L1 |
| 服务端爆炸摧毁 TNT | toBlow 含 TNT 方块（wasExploded） | `AddEntityPacket(65)` 在 `ExplodePacket` 之前广播 | L1 |
| 客户端 AddEntity 65（无 movement） | `AddEntityPacket{900,65,(2.5,64.5,3.5)}` | level.primed_tnts +1：type=65、id=900、life=80、pos、速度 0 | L1 |
| 客户端 AddEntity 65（data>0） | `...xd=0.1,yd=0.2,zd=-0.1,data=1` | `lerp_motion` → 速度 (0.1,0.2,-0.1) | L1 |
| 客户端未移植类型 | type=66 等 | 不创建实体（差异保持） | L1 |
| 客户端 RemoveEntity | entity_id=900 | primed_tnts 中对应实体 `removed=true`（其余不变） | L1 |
| 端到端 | 登录后 server→client AddEntityPacket(65) → RemoveEntityPacket | client primed_tnts 出现（life=80/pos 一致）后被移除 | L1 |

## 3. 源行为笔记

- `getAddPacketFromEntity`（:54-92）：`isMob && !isPlayer` → `AddMobPacket`（minecraft->player 非空）；`isPlayer` → NULL；`isItemEntity` → `AddItemEntityPacket` + 速度回写；`isHangingEntity` → `AddPaintingPacket`；else → `type=getEntityTypeId()`、`data=getAuxData()`、IdFallingTile 特殊 `data = -(tile | data<<16)`、`AddEntityPacket(entity, data)`；
- `AddEntityPacket(const Entity* e, int data)`（AddEntityPacket.h:16-27）：`entityId, type, x, y, z, _data=data`；仅 `hasMovementData()`（`_data > 0`）时 `xd/yd/zd = e->xd/yd/zd`，write 时 `short = (short)(8000*clamp(v,-3.9,3.9))`；
- `Entity::getAuxData()`（Entity.cpp:951-953）返回 0（PrimedTnt 未覆写）→ AddEntityPacket data=0，不带速度；
- `entityAdded`（:93-105）：`packet = getAddPacketFromEntity(e)`；`isMob && !isPlayer` → `redistributePacket(packet, rakPeer->GetMyGUID())`；否则 `raknetInstance->send(packet)`（广播）；
- `entityRemoved`（:107-117）：`!isPlayer` → `RemoveEntityPacket(entityId)`，`isPlayer` → `RemovePlayerPacket(e)`；均 `redistributePacket(..., GetMyGUID())`；
- `EntityFactory::CreateEntity`（EntityFactory.cpp:18）：`IdPrimedTnt → new PrimedTnt(level)`（默认构造 life=80、速度 0）；
- 客户端 `handle(AddEntityPacket*)`（:188-230）：`e = CreateEntity(type)`；`e->entityId = packet->entityId; e->setPos(x,y,z);` switch（FallingTile/Arrow 专用）；`if (hasMovementData()) e->lerpMotion(xd,yd,zd); putEntity(entityId, e)`。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - `LevelEntity` 新增 `PrimedTnt(&'a PrimedTnt)` 变体；
  - `get_add_packet_from_entity` 新增 `LevelEntity::PrimedTnt` 分支（通用 `AddEntityPacket`：type=65、data=0、xd/yd/zd=0）；
  - 新增 `entity_added(entity, minecraft_has_player, sink)`（Mob → `send_except(..., server_guid)`；其余 → `send_all`）；
  - 新增 `entity_removed(entity, sink)`（Player → `RemovePlayerPacket`；其余 → `RemoveEntityPacket`；均 `send_except(..., server_guid)`）；
  - 新增私有 `announce_new_primed_tnts(level, before, sink)`：对 `level.primed_tnts[before..]` 逐个 `entity_added`（源 `Level::addEntity → entityAdded`；Rust 无监听回环，调用方补发）；
  - `handle_use_item` 新增 `sink` 参数；TNT 分支：记录 `before = level.primed_tnts.len()` → `use_tile` → `announce_new_primed_tnts`（AddEntity 先）→ `tile_changed`（UpdateBlock 后，源 `TntTile::use` 的 `setTile(0)` 触发 levelChanged）；
  - `handle_remove_block`：`tile_tnt::destroy` 前后记录/补发 `announce_new_primed_tnts`；
  - `explode`：`level.explode` 前记录 `before_tnt`，返回后（finalize 的 wasExploded 已加入）`announce_new_primed_tnts`（先于 `ExplodePacket` 的 `send_all`）；
  - `ServerNetworkCallback::handle_use_item` 透传 `&mut *self.sink`；
- `crates/mc-net/src/client_handler.rs`：
  - `handle_add_entity` 新增 `IdPrimedTnt(65)` 分支：`PrimedTnt::new_default(&level.counter)`（源 `new PrimedTnt(level)`）→ `entity_id = packet.entity_id` → `set_pos` → `has_movement_data → lerp_motion` → `level.primed_tnts.push`；
  - `handle_remove_entity` 既有 `level.remove_entity` 已含 primed_tnts 分支（091）；
- 测试：server/handler 单测 + client 单测 + `raknet_instance_handlers` 端到端（AddEntity 65 / RemoveEntity）。

差异登记：
1. 源 `Level::addEntity/removeEntity` 经 `_listeners → ServerSideNetworkHandler::entityAdded/Removed` 广播；Rust `Level` 无 listener 回环 → 新增 handler 方法并在调用方动作后补发；本卡仅接线 TNT 路径（handle_use_item TNT / handle_remove_block destroy / explode wasExploded）；其余 `entityAdded/Removed`（AddMob/AddPlayer/AddItemEntity/RemovePlayer/RemoveEntity）仍为既有差异；
2. 源 `entityRemoved` 由 `Level::tickEntities` 清理 removed 实体时触发；Rust 服务端主循环（mc-server）仍为 stub、无 `tickEntities` 调用 → `RemoveEntityPacket` 的自动触发未接线（仅提供 `entity_removed` 方法 + 单测；客户端 `handle_remove_entity` 已有）；
3. `get_add_packet_from_entity` 通用分支仅 PrimedTnt；`IdFallingTile` 的 `data = -(tile | data<<16)` 未移植（FallingTile 未移植）；`isHangingEntity`/Painting 未移植；
4. 客户端 `handle_add_entity` 仍跳过 IdFallingTile(66)/IdArrow(80)/IdSnowball(81)/IdThrownEgg(82)/IdPainting(83)；`putEntity` → `level.primed_tnts.push`（Rust Level 分表存储既有差异）；
5. `handle_use_item` 签名新增 `sink`（源 use 内 setTile 广播依赖成员 raknetInstance；Rust 无回环 → 显式传入）；
6. 源 `Entity::setPos` 在 `CreateEntity` 后调用（客户端 AddEntity）；Rust `PrimedTnt::new_default` 构造后 `set_pos` 等价；客户端 TNT 后续位置/速度同步（MoveEntity/SetEntityMotion 服务端路径）未接线、服务端 tick 未接线 → 客户端本地 tick 与服务器可能漂移（差异登记）；
7. 源 entityAdded 的 AddMob 广播走 `redistributePacket(packet, GetMyGUID())`（排除服务器自身）；Rust `entity_added` 的 Mob 分支同用 `send_except(server_guid)`（与既有 `redistribute_packet` 语义一致）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `get_add_packet_from_entity(LevelEntity::PrimedTnt)` 输出 `AddEntityPacket(type=65, data=0, 速度 0)`；
- [x] `entity_added`（非 Mob `send_all`、Mob `send_except(server_guid)`）与 `entity_removed`（RemoveEntity/RemovePlayer）行为与源一致；
- [x] TNT `use` 广播顺序 AddEntity → UpdateBlock；RemoveBlock data=1 广播 AddEntity；data=0 不广播；
- [x] 爆炸 wasExploded 的 AddEntity 先于 ExplodePacket；
- [x] 客户端 `handle_add_entity` IdPrimedTnt（默认构造 / movement data）与未移植类型跳过；
- [x] 客户端 `handle_remove_entity` 移除 PrimedTnt；
- [x] 端到端 AddEntity/RemoveEntity 65 到客户端；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：PrimedTnt AddEntity/RemoveEntity 网络接线 + 客户端 IdPrimedTnt + TNT use 广播补漏 |
| 测试 | `mc-net --lib` **271/271**（新增 `get_add_packet_from_entity_primed_tnt_uses_generic_add_entity`、`entity_added_and_removed_broadcast_semantics`、`explode_broadcasts_add_entity_for_was_exploded_tnt_before_explode_packet`、`client_add_entity_primed_tnt_uses_default_ctor_and_movement`；更新 `server_use_item_on_tnt_with_flint_and_steel_ignites_primed_tnt`（AddEntity+UpdateBlock 断言）、`handle_remove_block_tnt_destroy_hook_ignites_only_with_explode_bit`（AddEntity 断言）与既有 use_item 调用签名）；`raknet_instance_handlers` **35/35**（新增 `server_primed_tnt_add_entity_and_remove_entity_reach_client_after_login`）；`cargo test -p mc-world -p mc-net` 全绿（golden_tnt 8、golden_explosion 11、golden_level 29、golden_kinds 31 等不变） |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) `AddEntityPacket(entity, data)` 的 `data` 取 `Entity::getAuxData()`（基类 0）→ PrimedTnt 的 AddEntity 不携带速度（源同），客户端 TNT 初速为默认构造的 0；(2) 源 `TntTile::use` 的 `level->setTile(x,y,z,0)` 经 LevelListener 触发 `tileChanged` 广播 UpdateBlock，而 PORT-NET-091 的 handler 分支直接 return 未补发 → 本卡补上并锁定顺序（destroy 的 AddEntity 先、setTile 的 UpdateBlock 后）；(3) `Level::explode` 的 `wasExploded` 生成 PrimedTnt 后，handler 在 ExplodePacket 之前补发 AddEntityPacket（源在 finalize 内即 addEntity）；(4) 客户端 `handle_add_entity` 的 PrimedTnt 必须用默认构造（life=80/速度 0）而非 `new_at`（带随机初速度）——源 EntityFactory 即 `new PrimedTnt(level)`。 |
| 后续 | PORT-NET-093：继续差异收敛（ContainerMenu/GUI、未移植实体 Painting/FallingTile/Arrow/Egg/Snowball、StartGame 平台层、HeavyTile/StoneSlab/流体 onPlace、Creeper/BedTile 调用方、TNT 服务端 tick/RemoveEntity 自动广播）或 ADR-002 阶段 4 |