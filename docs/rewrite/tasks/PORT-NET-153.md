---
id: PORT-NET-153
title: "ADR-002 阶段 4c 后续-22：存档实体回放（entities.dat → Level）与保存补全（掉落物 / TNT / 下落方块 / 方块实体）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/entity_factory.rs
  - crates/mc-world/src/entity/mod.rs
  - crates/mc-world/src/entity/item.rs
  - crates/mc-world/src/level.rs
  - crates/mc-client/src/world_storage.rs
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-153.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-138]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-138 差异 5 的收口）

PORT-NET-138 登记的缺口：`entities.dat` 读取后**未回放到 Level**（源 `loadEntities → addEntity` 未实现）；
`entities.dat` 只写 mobs，未写 item entities / primed TNT / falling tiles / tile entities。
本卡补齐这两处，使「保存 → 退出 → 再进入」的存档内容与原版一致。

## 1. 目标

1. 新模块 `mc-world::entity::entity_factory`（源 `world/entity/EntityFactory.cpp:26-57`）：
   `load_entity(tag, counter, random) -> Option<LoadedEntity>`：`id<64` → `mob_spawner::create_mob`；
   `64` → `ItemEntity::new_default`；`65` → `PrimedTnt::new_default`；`66` → `FallingTile::new_default`；
   其余 → `None`；重建后 `Entity::load` + 各子类 `read_additional_save_data`；
   ItemEntity 另做源的「物品非法丢弃」校验（`isNull` / `id<0` / `item_table::item(id).is_none()`）；
2. `ItemEntity::new_default(counter)`（源 `ItemEntity.cpp:36-49`）——存档重建用默认构造；
3. `Level::add_item_entity(ItemEntity)`（源 `Level::addEntity`，Level.cpp:1004-1030 的世界侧子集）；
   `Level::spawn_item` 改为复用（保持 `notify_entity_added` + `order_push` 一致）；
4. `mc_client::world_storage::save_world` 的 `entities.dat` 段补全：
   `Entities` = 按 `level.entity_order` 插入序（源 `level->entities` 单表序）输出 mobs / item entities /
   primed TNT / falling tiles（Player 跳过：Rust `entity_type==0` 时 `Entity::save` 恒 false，玩家另存 loadedPlayerTag）；
   `TileEntities` = 全部区块 `tile_entity_tags()`（`should_save` 过滤）；
5. `load_world_data` 末尾新增 `replay_entities`：先 `Entities` 逐个重建并 `add_*`，再 `TileEntities`
   经 `StoredTileEntity::load_static` + `chunk.entities.add_tile_entity`（源 `LevelChunk::addTileEntity`）；
6. 测试：`save_and_load_world_replays_entities_from_entities_dat`（mob/掉落物/TNT/下落方块/箱子 TE round-trip）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | Mob 回放 | 存档前 `add_mob`（Zombie，health=9，pos=(11.5,70,11.5)） | 读回 `mobs.len()==1`、health/pos/entity_type 一致 | L1 |
| 2 | 掉落物回放 | `spawn_item(12.5,70,12.5, id=4, count=3)` | 读回 `item_entities.len()==1`、`item.id==4 && item.count==3` | L1 |
| 3 | TNT 回放 | `PrimedTnt::new_at` + `life=42` | 读回 `primed_tnts.len()==1`、`life==42` | L1 |
| 4 | 下落方块回放 | `FallingTile::new_at(...,tile=12)` + `time=7` | 读回 `falling_tiles.len()==1`、`time==7` | L1 |
| 5 | 方块实体回放 | `set_tile(54)` + `set_tile_entity(Chest)` | 读回 `get_tile_entity(4,70,4)` 为 `Chest` | L1 |
| 6 | 未知/非法条目 | `id` 缺失 / 负数 / 未知类型 / ItemEntity 空物品 | `load_entity` 返回 `None`（源 NULL） | L1 |

## 3. 源行为笔记

- `EntityFactory::loadEntity`（EntityFactory.cpp:26-57）：无 `id` → NULL；`id<0` → LOGE + NULL；
  `id<64` → `MobFactory::CreateMob(id, level)`；否则 `CreateEntity(id)`（64 ItemEntity / 65 PrimedTnt / 66 FallingTile /
  Arrow / ThrownEgg / Snowball / Painting）；建好后 `e->load(tag)`；ItemEntity 的 `item` 为 null 或 id 越界 → delete + NULL；
- `ExternalFileLevelStorage::saveEntities`（:455-517）：遍历 `level->entities` 单表，`e->save(tag)` 成功的写入 `Entities`；
  遍历 `level->tileEntities` 全局表，`shouldSave()` 后 `save(tag)` 写入 `TileEntities`；
- `ExternalFileLevelStorage::loadEntities`（:519-595）：`Entities` 逐个 `EntityFactory::loadEntity` → `level->addEntity(e)`；
  `TileEntities` 逐个 `TileEntity::loadStatic` → `level->getChunkAt(x,z)`，chunk 存在且 `!hasTileEntityAt(e)` → `chunk->addTileEntity(e)`，否则 delete；
- `Level::loadEntities`（Level.cpp:2194-2197）→ `levelStorage->loadEntities(this, NULL)`；调用点在 `Minecraft::prepareLevel`
  的「旧关卡」分支（Minecraft.cpp:415：`level->saveLevelData(); level->loadEntities();`），早于 `_levelGenerated` 建玩家；
- `ItemEntity` 默认构造（ItemEntity.cpp:36-49）：只设 size / heightOffset / bobOffs，不置坐标（由 `load` 覆盖）；
- `Entity::load`（Entity.cpp:847-893）：Pos/Motion/Rotation/FallDistance/Fire/Air/OnGround，末尾 `readAdditionalSaveData`；
  坐标按 `bbWidth/2 + 0.001` 向内 clamp 到 `[0, LEVEL_WIDTH/DEPTH]`。

## 4. 映射设计

- `crates/mc-world/src/entity/entity_factory.rs`（新）：`LoadedEntity` 四臂枚举 + `load_entity`；
- `crates/mc-world/src/entity/mod.rs`：`pub mod entity_factory;`；
- `crates/mc-world/src/entity/item.rs`：`ItemEntity::new_default`；
- `crates/mc-world/src/level.rs`：`add_item_entity`；`spawn_item` 复用；
- `crates/mc-client/src/world_storage.rs`：`save_world` 的 entities.dat 段（按 `entity_order` 分发 + 区块 TE 汇总）、`replay_entities`；
- 差异登记：
  1. 源 `Entities` 含玩家（`e->save` 写 `id=getEntityTypeId()`，重载时 MobFactory 不识别 → LOGE 丢弃）；Rust `Player::mob.entity.entity_type==0` → `Entity::save` 返回 false，故直接跳过（玩家状态走 level.dat 的 `Player` compound）；
  2. 源 `TileEntities` 为全局 `level->tileEntities` 插入序；Rust 无全局表 → 按 `level.chunks`（BTreeMap 键序）+ 区块内 map 键序，顺序语义等价、次序不同；
  3. 源 `CreateEntity` 的 Arrow/ThrownEgg/Snowball/Painting 未移植 → `load_entity` 返回 `None`（同「未知类型」）；
  4. Mobile 构造的随机源：源 `Mth::random()` 全局，Rust 传 `level.random`（保存/读取会推进该序列，与源不推进不同；仅影响 mob 初始 yRot 等构造值，随后被 `load` 覆盖）；
  5. `ItemEntity::new_default` 的 `bobOffs`：源用 `Mth::random()`（不入存档、纯视觉），Rust 置 0.0 以免消耗随机序列；
  6. 回放时机：源在 `prepareLevel` 的旧关卡分支（线程内），Rust 在 `load_world_data` 同步完成（读取本身也是同步的，PORT-NET-138 差异 3）；
  7. `LoadedChunk::entities.tile_entities` 的 `add_tile_entity` 不校验方块类型（等价源 `LevelChunk::addTileEntity`），与 `Level::set_tile_entity`（校验 `isEntityTile`）不同——回放走前者；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `entities.dat` 保存 Entities（mobs/掉落物/TNT/下落方块，按插入序）+ TileEntities（全部区块 shouldSave）；
- [x] 读档回放：`Entities` → Level 对应分表，`TileEntities` → 区块 TE map；非法条目丢弃不 panic；
- [x] round-trip 单测覆盖 5 类内容；门禁全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-22：存档实体回放 + 保存补全 |
| 实现 | `mc-world`：`entity::entity_factory::load_entity`（+`LoadedEntity`，Mob 装箱）、`ItemEntity::new_default`、`Level::add_item_entity`（`spawn_item` 改为复用）、`entity/mod.rs` 模块声明；`mc-client`：`world_storage::collect_entity_tags`/`collect_tile_entity_tags`/`replay_entities`、`save_world` 的 entities.dat 段、`load_world_data` 末尾回放调用 |
| 测试 | `cargo test -p mc-client --lib world_storage::tests` **5/5**（+1 `save_and_load_replays_entities_and_tile_entities`：Mob health=9/pos、掉落物 id=4&count=3、TNT Fuse=42、FallingTile Time=7&tile=12、Chest TE）；`cargo test --workspace` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过（修 1 项 `large_enum_variant` → `Mob(Box<Mob>)`）；`python tools/golden/verify.py` 通过（files=203） |
| 后续 | 实体渲染层（item entity / primed TNT / falling tile 的模型与拾取）尚未移植，属渲染卡；源 `loadEntities` 的 `getChunkAt` 懒加载（区块未加载时 TE 丢弃）未建模 |
