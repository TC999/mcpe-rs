---
id: PORT-WORLD-043
title: "LevelChunk 的 Entities/TileEntities 段与 entities.dat 存档闭环"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/storage/entities_dat.rs
  - crates/mc-world/src/storage/mod.rs
  - crates/mc-world/src/tile_entity/nether_reactor.rs
  - crates/mc-world/src/tile_entity/mod.rs
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-world/src/entity/kinds.rs
  - crates/mc-world/tests/golden_entities.rs
depends_on: [PORT-WORLD-038, PORT-WORLD-030, PORT-WORLD-031, PORT-WORLD-039]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

关闭 038 登记的存档缺口：LevelChunk 的 Entities / TileEntities 段与
ExternalFileLevelStorage 的 entities.dat 文件闭环（实体存档可写可读）。

## 2. 行为规格（Spec 摘要）

### 2.1 entityBlocks（LevelChunk.cpp:405-437 / 469-543）
- addEntity：yc = floor(y/16)，钳 [0, 7]；按 yc 入桶；
- removeEntity(e, yc)：只移除首个匹配；
- countEntities：各桶求和；
- getEntities(except, bb)：yc0 = floor((bb.y0-2)/16)、yc1 = floor((bb.y1+2)/16)，
  钳 [0, 7]，命中 = 非 except 且 AABB 相交。

### 2.2 tileEntities（LevelChunk.cpp:578-627）
- 键为**区块局部坐标** (x, y, z)；
- addTileEntity(te)：绝对坐标 → 局部（x - chunkX*16）；
- hasTileEntityAt(TileEntity*)：te.x & 15 / te.z & 15；
- removeTileEntity：局部坐标。

### 2.3 entities.dat（ExternalFileLevelStorage.cpp:455-595）
- 文件 = "ENT\0" + i32 version(1) + i32 numBytes + NBT payload；
- payload = Compound{ "Entities": List<Compound>, "TileEntities": List<Compound> }；
- Entities：level->entities 逐个 e->save(tag)，false 则丢弃；
- TileEntities：只写 shouldSave() 的；
- 读入：numBytes <= left && numBytes > 0，否则整体忽略；非 Compound 元素跳过。

### 2.4 TileEntity 工厂（TileEntity.cpp:18-110）
- loadStatic：按 "id" 字符串查表 → 建实例 → load(tag)；未知 id → NULL；
- NetherReactor 的 load：IsInitialized=false 时**不读** Progress/HasFinished（:78-81）。

### 2.5 EntityFactory 分派（EntityFactory.cpp:26-57）
- id < 0 → 报错返回 NULL；id < 64 → MobFactory::CreateMob；否则 CreateEntity；
- MobFactory 覆盖 9 种 mob（Chicken/Cow/Pig/Sheep/Creeper/Zombie/Skeleton/Spider/PigZombie）。

## 3. 源行为笔记

- entityBlocks 上限 8 桶（128/16），y 超界一律钳到最后桶，不报错。
- getEntities 的 ±2 格外扩是**桶级**过滤，真正的 AABB 相交在遍历时做。
- 源 addTileEntity 与 setTileEntity 的职责不同：前者算局部坐标并判重，后者才是真正的插入。
- 源 ChestTileEntity::shouldSave 只写非空箱子；空箱子不落盘。
- 源 TileEntity::save 的类型名来自 initTileEntities 的静态映射，未映射 → save 返回 false。
- 源 NetherReactorTileEntity::save 有副作用（level->setNightMode），存档层不复制该副作用。

## 4. 映射设计

- storage/entities_dat.rs：ChunkEntities（entityBlocks + tileEntities）、StoredTileEntity 枚举
  （Furnace/Chest/Sign/NetherReactor）、load_static / save 多态分发、write_entities_dat /
  read_entities_dat 文件闭环、classify_entity_id / mob_type_supported / object_type_supported。
- tile_entity/nether_reactor.rs：NetherReactor 的存档字段子集（反应堆运行逻辑属后续卡）。
- entity/mob.rs：Mob::save / Mob::load（源 Entity::save + addAdditonalSaveData 链）。
- entity/kinds.rs：spawn_kind 补齐 entity_type（源 getEntityTypeId 覆写），否则 Entity::save 恒 false。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [x] entityBlocks：y 分段/越界钳制/首个匹配移除/countEntities/±2 格桶过滤/AABB+except 过滤
- [x] tileEntities：局部坐标键/掩码等价位置/shouldSave 过滤/移除
- [x] entities.dat：文件头（ENT\0 + version + numBytes）/round-trip 字节等价/缺失与越界拒绝
- [x] TileEntity 静态加载：四种类型分派、未知 id → None、NetherReactor 未初始化不读字段
- [x] 实体 save 链：removed / entityType==0 不写；id 分派与工厂覆盖表一致
- [x] 变异测试 ≥4（桶钳 8、局部坐标键、±2 格外扩、shouldSave 过滤）
- [x] fmt / clippy -D warnings / test / verify.py 全绿

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| entityBlocks 元素 | Entity* | entityId（i32） | 避免裸指针网（ADR-003 待决） |
| TileEntity 容器 | std::map<TilePos, TileEntity*> | BTreeMap<(i32,i32,i32), StoredTileEntity> | 值语义 + 枚举多态 |
| NetherReactor::save 副作用 | level->setNightMode(true) | 不执行（存档层无 Level） | 副作用归 Level 卡 |
| Entity::load 的 errorState | tag->errorState == 0 | NBT 解码失败 → None | Rust 无全局错误状态 |
| 实体 AABB 相交 | e->bb.intersects(bb) | 由调用方提供 aabb_of 闭包 | LevelChunk 不持有实体 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | cargo test -p mc-world --test golden_entities：**19/19 通过** |
| 变异测试 | 4/4 捕获（桶钳 8、局部坐标键、±2 格外扩、shouldSave 过滤） |
| 字节等价 | entities.dat 文件头 + payload 与再编码字节完全一致（ListTag 空列表类型 TAG_Byte 语义已锁定） |
| 回归 | cargo test -p mc-world 全绿（45 个测试二进制，0 失败） |
| fmt / clippy | cargo fmt --all / cargo clippy -p mc-world --all-targets -- -D warnings 全绿 |
| verify.py | files=168, inputs=1, generator=golden@PORT-WORLD-025 |
| 已知未覆盖 | LevelStorageSource 目录管理、LevelChunk 打包进 RegionFile 的 updateMap 段、实体工厂的 mob 具体构造（MobFactory 仅覆盖表判定） |
| 下一步 | S1 实机验收（Level 主循环 + Windows 单人可玩） |
