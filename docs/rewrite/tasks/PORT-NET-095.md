---
id: PORT-NET-095
title: "阶段 3 差异收敛：服务端 tick seam（handler `tick_entities`）+ PrimedTnt 爆炸事件记录/广播 + FallingTile AddEntity(66)/RemoveEntity 广播与客户端 IdFallingTile 解码"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/primed_tnt.rs
  - crates/mc-world/src/explosion.rs
  - crates/mc-world/src/level.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/src/client_handler.rs
  - docs/rewrite/tasks/PORT-NET-095.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-092, PORT-NET-093, PORT-NET-091]
equivalence: L1
estimate: 0.75d
---

## 1. 目标

收敛 PORT-NET-092/093 登记的差异：「TNT 服务端 tick/RemoveEntity 自动广播未接线」「FallingTile AddEntity(66) 与客户端 IdFallingTile 未接线」，
并在 handler 提供源 `MinecraftServer`/`ServerLevel` 主循环的 headless tick seam：
`level->tickEntities()` → `level->tick()` + `ExplodePacket`/`entityAdded`/`entityRemoved` 广播。

源路径：
- `Minecraft.cpp:508-602`（每 tick：gameMode → input → `level->tickEntities()` → `level->tick()`）；
- `Level::tickEntities`（Level.cpp:1330-1380）：实体 tick（`PrimedTnt::tick` 内 `Level::explode`）、removed 实体清理 → `entityRemoved`；
- `Level::explode`（Level.cpp:1658-1672）：`ExplodePacket` 经 `raknetInstance->send` 广播；
- `ServerSideNetworkHandler::getAddPacketFromEntity`（:54-92）IdFallingTile 分支（:77-80）`data = -(ft->tile | (ft->data << 16))`；
- `ClientSideNetworkHandler::handle(AddEntityPacket*)`（:188-230）IdFallingTile 分支（:206-211）：`data = -packet->data(); tile = data & 0xff; data >>= 16;`；
- ServerSideNetworkHandler `entityAdded`（:93-105）/`entityRemoved`（:107-117）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `PrimedTnt::tick` 引信耗尽 | life=1、非客户端 | `remove()` + `level->explode(NULL,x,y,z,3.1)`，返回 `Some(toBlow)`；否则 `None` | L1 |
| `Level::tick_primed_tnts` | 列表含 life=1 TNT | 逐实体 tick；返回 `Vec<ExplosionEvent{x,y,z,r,to_blow}>`；列表 retain 非 removed | L1 |
| `Level::tick_entities` | — | 返回本 tick 内爆炸事件（来自 tick_primed_tnts）；FallingTile tick 无事件 | L1 |
| handler `tick_entities` | 服务端 Level + sink | 先 `level.tick_entities`（含爆炸/引信），再 `level.tick()`（含 tickPendingTicks）；tick 前后的 PrimedTnt/FallingTile id 差量补播 AddEntity/RemoveEntity；爆炸事件按序播 `ExplodePacket`；MobLevel 掉落按坐标落盘 | L1 |
| PrimedTnt 引信爆炸广播 | stone 层 + TNT 方块(8,64,8) + life=1 PrimedTnt(8.5,64,8.5) | sink：`AddEntity(65)`（wasExploded 链式 TNT，含 life∈[10,29]）先于 `ExplodePacket`；`RemoveEntity(原 TNT id)`（send_except）；世界 (8,64,8) 清 0，primed_tnts 仅剩链式 TNT | L1 |
| FallingTile AddEntity 编码 | FallingTile(tile=12,data=3) | `AddEntityPacket{type_=66, data=-(12\|(3<<16)), xd/yd/zd=0}` → `has_movement_data()==false` | L1 |
| tick seam 下 FallingTile 生成 | 5×5 区块、沙(8,70,8)、time=0 | 第 2 次 tick（time=2）经 pending tick 生成 FallingTile(8.5,70.5,8.5,12,0)；sink 播 `AddEntity{type_=66,data=-12}` | L1 |
| 客户端 IdFallingTile | `AddEntityPacket{930,66,(8.5,70.5,8.5),data=-(12\|(3<<16))}` | `falling_tiles` +1：type=66、tile=12、data=3、time=0、pos、速度 0 | L1 |
| 客户端其它 FallingTile | `data=-(13\|(15<<16))` | tile=13、data=15 | L1 |
| 客户端 RemoveEntity | entity_id=930 | 对应 falling tile `removed=true`；其它不动 | L1 |
| 客户端未移植类型 | type=80/81/82/83 等 | 跳过（差异保持） | L1 |

## 3. 源行为笔记

- `PrimedTnt::tick`（PrimedTnt.cpp:47-73）：`life--`；`!isClientSide && life<=0` → `remove(); explode();`（否则 `addParticle(smoke)`）；
- `PrimedTnt::explode`（:75-79）：`float r=3.1f; level->explode(NULL, x, y, z, r);`；
- `Level::explode`（Level.cpp:1663-1672）：`Explosion → explode → finalizeExplosion → ExplodePacket(x,y,z,r,toBlow)` 经 `raknetInstance->send`；
- `getAddPacketFromEntity`（:73-90）：`type=getEntityTypeId()`、`data=getAuxData()`；IdFallingTile 时 `data = -(ft->tile | (ft->data << 16))`；`AddEntityPacket(entity,data)`；负 data → `hasMovementData()==false`；
- 客户端 `handle(AddEntityPacket*)`（:198-214）：`e = CreateEntity(type); e->entityId=...; e->setPos(x,y,z);` `case IdFallingTile: { int data = -packet->data(); ft->tile=data&0xff; ft->data=data>>16; }` **缺少 `break`**（落入 IdArrow 分支：`level->getEntity(packet->data())`，负 data 通常无实体 → 无动作）；`if (hasMovementData()) lerpMotion`；`putEntity`；
- `entityRemoved`（:107-117）：非玩家 `RemoveEntityPacket(entityId)`、玩家 `RemovePlayerPacket(e)`，均 `redistributePacket(..., GetMyGUID())`。

## 4. 映射设计

- `crates/mc-world/src/explosion.rs`：新增 `pub struct ExplosionEvent { x, y, z, r, to_blow: Vec<Pos> }`（源 `Level::explode` 内 `raknetInstance->send` 的记录载体）；
- `crates/mc-world/src/entity/primed_tnt.rs`：`EXPLOSION_RADIUS=3.1`；`PrimedTnt::tick` / `explode` 返回 `Option<Vec<Pos>>`（`Some(toBlow)` = 本 tick 引信耗尽）；
- `crates/mc-world/src/level.rs`：`tick_primed_tnts` / `tick_entities` 返回 `Vec<ExplosionEvent>`（`tick_entities` 透传 tick_primed_tnts 的事件；调用方 mc-client 忽略返回值）；
- `crates/mc-net/src/server_handler.rs`：
  - `LevelEntity` 新增 `FallingTile(&FallingTile)`；`get_add_packet_from_entity` 增加 IdFallingTile 分支（`type_=66`、`data=-(tile|(data<<16))`、速度 0）；
  - `entity_removed` 非玩家分支抽为 `entity_removed_id(entity_id, sink)`（供 tick 差量补发）；FallingTile 分支同样走 RemoveEntity；
  - 新增 `tick_entities(&self, level: Option<&mut Level>, sink, random)`：记录 tick 前 `primed_tnts`/`falling_tiles` id → `level.tick_entities(random, &mut ServerMobLevel)` → `level.tick()` → 落盘 `ServerMobLevel.spawns` → 新增 id 播 `entity_added`（PrimedTnt/FallingTile）→ 消失/removed id 播 `entity_removed_id` → 逐条 `ExplosionEvent` 播 `ExplodePacket`（`to_blow` 转 `TilePos`）；
- `crates/mc-net/src/client_handler.rs`：`handle_add_entity` 增加 `IdFallingTile(66)` 分支：`data = -packet.data; tile = data & 0xff; data >>= 16;` → `FallingTile::new_default` + tile/data/entity_id/set_pos（负 data 无 movement）→ `level.falling_tiles.push`；
- 测试：mc-net 单测 4 项（FallingTile 编码 / tick seam 爆炸+链式 TNT+RemoveEntity / tick seam FallingTile 生成 / 客户端解码+移除）。

差异登记：
1. 源 `MinecraftServer`/`ServerLevel` 主循环未移植 → `ServerSideNetworkHandler::tick_entities` 为 headless tick seam（调用方需按 tick 频率驱动；源服务端循环属后续卡）；
2. 源实体移除广播在 `tickEntities` 清理阶段发出；Rust 在 tick 后按 id 差量补发（顺序差异）；同 tick 多个爆炸时，源在每个爆炸内立即发 `AddEntity`(wasExploded) 再发 `ExplodePacket`，Rust 先集中发本 tick 新增实体再按事件序发 `ExplodePacket`（单爆炸时与源顺序一致）；
3. `AddItemEntity`/`AddMob` 的 entityAdded 广播仍为既有差异（tick 内掉落仅落盘，无 AddItemEntity 广播）；
4. 客户端 IdFallingTile 源 `switch` 缺 `break` 会落入 IdArrow 分支（以负 data 查 owner，通常无动作）→ 不建模 fallthrough（差异登记）；
5. `Level::tick_entities` 返回值变更（`Vec<ExplosionEvent>`），mc-client play loop 忽略（客户端 `isClientSide` 不爆炸）；
6. `ExplosionEvent` 的 x/y/z/r 取 `PrimedTnt` 坐标与 `EXPLOSION_RADIUS`（源 `Level::explode` 入参）；`to_blow` 为 `TilePosSet` 顺序；
7. 服务端 tick seam 中 `ServerMobLevel` 的 HURT/DEATH 广播经 sink 即时发送；死亡掉落按坐标落盘（AddItemEntity 广播差异同上）；
8. `PrimedTnt::tick` 仍不调 `baseTick`（源同）；客户端侧引信耗尽不爆炸（源同）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `PrimedTnt::tick/explode` 返回 toBlow；`Level::tick_primed_tnts`/`tick_entities` 返回爆炸事件；
- [x] handler `tick_entities`：实体 tick + level tick、AddEntity/RemoveEntity 差量广播、ExplodePacket 按序广播、掉落落盘；
- [x] FallingTile AddEntity(66) 负 data 编码与 `has_movement_data()==false`；tick seam 生成 FallingTile 时广播；
- [x] 客户端 IdFallingTile 解码（tile/data）与移除；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：服务端 tick seam + TNT 爆炸事件广播 + FallingTile/RemoveEntity 网络接线 |
| 测试 | `mc-net --lib` **275/275**（新增 `get_add_packet_from_entity_falling_tile_encodes_negative_data`、`tick_entities_broadcasts_explosion_add_and_remove_entity`、`tick_entities_broadcasts_falling_tile_add_entity`、`client_add_entity_falling_tile_decodes_negative_data`）；`raknet_instance_handlers` **35/35**；`golden_tnt` **8/8**；`golden_heavy_tile` 9/9、`golden_explosion` 11/11、`golden_level` 29/29、`golden_kinds` 32/32、`golden_tile_drop` 9/9、`golden_mob` 22/22；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源 `Level::explode` 的 `ExplodePacket` 在爆炸调用点内部发出（PrimedTnt tick 期间），Rust 需把 toBlow 从 `PrimedTnt::tick` 一路返回到网络层；(2) FallingTile 的 AddEntity 编码是**负 data**（`-(tile\|(data<<16))`），客户端先取负再解码 `tile=data&0xff / data>>16`；(3) 源客户端 `case IdFallingTile` 缺 `break` 落入 IdArrow 分支（负 data 查 owner 通常无动作）；(4) 源 `entityRemoved` 用 `redistributePacket(..., GetMyGUID())` → `send_except(server_guid)`（RecordSink 的 `except` 通道，测试需断言 except 而非 all）；(5) tick seam 需先记录 id 快照再 tick，才能差量补发 Add/Remove。 |
| 后续 | PORT-NET-096：继续差异收敛（Tile::use：床/箱子/工作台/门；流体代码动态 onPlace；ContainerMenu/GUI；未移植实体 Arrow/Egg/Snowball/Painting；StartGame 平台层；Creeper/BedTile 调用方；Sheep NBT/剪毛 interact；服务端 AddItemEntity/AddMob 广播）或 ADR-002 阶段 4 |