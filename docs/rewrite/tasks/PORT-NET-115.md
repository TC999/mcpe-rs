---
id: PORT-NET-115
title: "ADR-002 阶段 4b-3c-4：ChunkSource::tick（no-op） + tickEntities 的 tileEntities tick 与 pendingRemoved 清理"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-net/src/server_level.rs
  - crates/mc-world/tests/golden_level.rs
  - docs/rewrite/tasks/PORT-NET-115.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-114]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

1. **tileEntities tick**（`Level.cpp:1405-1432`）：`Level::tickEntities` 的 tileEntities 段——
   `for te in tileEntities { if (!te->isRemoved() && te->level != NULL && hasChunkAt(x,y,z)) te->tick();
   if (te->isRemoved()) { 移除列表项 + chunk.removeTileEntity(x&15,y,z&15) } }`；
2. **tileEvent 广播**：TE tick 内 `ChestTileEntity::tick` → `level->tileEvent(x,y,z,EVENT_SET_OPEN_COUNT,openCount)`
   （ChestTileEntity.cpp:173-176）→ `ServerSideNetworkHandler::tileEvent` → `TileEventPacket` 广播；
3. **ChunkSource::tick**：`Level::tick` 调 `_chunkSource->tick()`（`ChunkCache::tick`：`storage->tick()` + `source->tick()`）；
   源 `RandomLevelSource::tick()` 直接 `return false;`（RandomLevelSource.cpp:655-657）、`ChunkStorage::tick()` 默认空
   → **实质 no-op**（Rust 无 ChunkSource 抽象，登记等价 no-op，不改代码）；
4. **pendingRemoved 清理**（`Level.cpp:1360-1401`）：Rust 现状核查——`tick_mobs`（1173）/`tick_item_entities`（1378）
   /`tick_primed_tnts`/`tick_falling_tiles` 已 `retain(|!removed|)`；玩家由 `remove_entity` 即时移除（really_remove_if_player）
   或 `on_disconnect` → 既已等价；`_pendingPlayerRemovals` 16 tick 延迟 / `entityIdLookup` / 全局 `tileEntities` 列表
   为既有差异（登记）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 熔炉点燃 | Furnace TE 槽0=铁矿(15)、槽1=煤(263)（1 个），tile 61 | `tick_tile_entities` 后 tile→62（furnace_lit）；`is_lit()`；煤被消耗（槽1 null）；TE 保留 | L1 |
| 熔炉熄灭 noDrop | lit_time=1、无燃料无原料、结果槽=铁锭(265)，tile 62 | tile→62→61；结果槽保留；`level.item_entities` 空（源 `noDrop=true`） | L1 |
| 箱子 tick | Chest TE `open_count=1`，连续 80 tick | 每 80 tick `pending_tile_events` 记录 `(x,y,z,1,open_count)`；`openness` 收敛 1.0 | L1 |
| 移除 TE | TE `base.removed = true` | `tick_tile_entities` 后从区块 map 移除（源 erase + chunk.removeTileEntity） | L1 |
| TileEvent 广播 | `level.pending_tile_events = [(1,2,3,1,5)]` | `ServerLevel::tick` 发 `TileEvent{x:1,y:2,z:3,b0:1,b1:5}` 并清空 | L1 |
| tickEntities 接线 | handler `tick_entities_only`（tickEntities 实体段） | 熔炉被 tick（61→62） | L1 |
| ChunkSource::tick | — | 源 `RandomLevelSource::tick()`=false、`ChunkStorage::tick()` 空 → Rust no-op（等价） | L1 |

## 3. 源行为笔记

- `Level::tickEntities`（Level.cpp:1330-1380）：逐实体 tick → 移除 `removed && (!isPlayer || reallyRemoveIfPlayer)`（从区块实体段 + `entities` + `entityIdLookup`，`entityRemoved(e)`、`pendingRemovedEntities.push_back(e)`）→ `pendingRemovedEntities`：玩家入 `_pendingPlayerRemovals(e,16)`、非玩家 delete；`_pendingPlayerRemovals` 每 tick `--ticks`，0 时 delete；
- `tileEntities` 段（:1405-1432）：`updatingTileEntities = true`；`for te: if (!removed && level && hasChunkAt) te->tick(); if (removed) { tileEntities.erase; chunk.removeTileEntity; delete }`；`updatingTileEntities = false`；
- `pendingTileEntities`（:1434-1463）：合并新 TE 到列表/区块 + `sendTileUpdated`；
- `FurnaceTileEntity::tick`（FurnaceTileEntity.cpp:135-180）：`wasLit = litTime>0; --litTime; !isClientSide: litTime==0 && canBurn → litDuration=litTime=getBurnDuration(fuel)，消耗 1 燃料；isLit && canBurn → tickCount 到 200 → burn()；wasLit != lit → FurnaceTile::setLit(...)`；`changed → setChanged()`（`TileEntity::setChanged`（TileEntity.cpp:124-130）= `data = level->getData; level->tileEntityChanged(...)` → 只通知 LevelListener，ServerSideNetworkHandler 未覆写 → servless）；
- `FurnaceTile::setLit`（FurnaceTile.cpp:91-109）：`noDrop = true; setTile(lit ? 62 : 61); noDrop = false; setData(data); if (te) { te->clearRemoved(); setTileEntity(x,y,z,te); }`；
- `ChestTileEntity::tick`（ChestTileEntity.cpp:168-213）：`super::tick(); checkNeighbors(); if (++tickInterval >= 80) { tileEvent(x,y,z,EVENT_SET_OPEN_COUNT,openCount); tickInterval=0 }` + `oOpenness=openness` + open/close 音效/动画；
- `Level::tileEvent` → `ServerSideNetworkHandler::tileEvent` → `TileEventPacket(x,y,z,b0,b1)` 广播；
- `ChunkCache::tick`（ChunkCache.h:186-189）：`if (storage) storage->tick(); return source->tick();`；`RandomLevelSource::tick()`（RandomLevelSource.cpp:655-657）= `return false;`；`ChunkStorage::tick()`（ChunkStorage.h:26）= `{}`。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：
  - 新字段 `pending_tile_events: Vec<(i32,i32,i32,i32,i32)>`、`furnace_no_drop: bool`（`Level::new` 初始空/false）；
  - `on_tile_remove`：`61 | 62` 分支按 `furnace_no_drop` 决定是否 `drop_tile_entity_contents`（源 `FurnaceTile::onRemove` 的 `!noDrop`）——**修正 PORT-NET-086 登记的「noDrop 未建模」**；
  - `tick_entities` 末尾调用 `self.tick_tile_entities()`（源 tickEntities 的 tileEntities 段在实体 tick 之后）；
  - `pub fn tick_tile_entities(&mut self)`：遍历 `chunks`/`tile_entities` 键（BTreeMap 序）；取出 TE → `!removed && has_chunk_at` → dispatch（Furnace → `FurnaceTileEntity::tick(self, &FurnaceRecipes::init())`；Chest → `ChestTileEntity::tick(self, x, y, z)`；Sign/NetherReactor → 无动作）→ `!removed` 回写原位，否则丢弃（= 源 erase + removeTileEntity）；
  - `impl FurnaceLevel for Level`：`is_client_side`；`set_lit`（`data=get_data`；`furnace_no_drop=true; set_tile(lit?62:61); false; set_data(data); te→clear_removed+set_tile_entity`）；`on_changed` no-op；
  - `impl ChestLevel for Level`：`is_chest_at`（tile==54）；`chest_at`（该处为 Chest TE）；`tile_event_open_count` → `pending_tile_events.push((x,y,z,1,count))`；`play_sound` no-op；
- `crates/mc-net/src/server_level.rs`：`ServerLevel::tick` 开头取 `level.pending_tile_events` → `Packet::TileEvent(TileEventPacket{x,y,z,b0,b1})` 广播；
- 测试：`mc-world` `golden_level` +1（`tick_tile_entities_runs_furnace_and_chest_and_removes_removed`）；`mc-net` `server_level` +2（`tick_broadcasts_pending_tile_events`、`tick_entities_only_runs_tile_entity_ticks`）。

差异登记：
1. Rust 无全局 `tileEntities` 列表（TE 为各区块 `tile_entities` map）→ 遍历为 `chunks`/`tile_entities` 的 BTreeMap 键序，源为全局插入序；
2. `pendingTileEntities` 未建模（Rust 即时插入/懒创建，既有 PORT-NET-084 差异）；
3. `FurnaceTile::noDrop` 静态 → `Level.furnace_no_drop` 字段（本卡建模；源跨 Level 全局，行为等价于只在 set_lit 期间置位）；
4. `FurnaceTileEntity::tick` 内 `set_lit` 期间 TE 已从 map 取出（防 `&mut self` 冲突）→ `saved` 为 None（源捕获并恢复原 te）；`set_tile` 的 onPlace 先建默认 TE，tick 结束回写更新后的原 TE（终态等价）；
5. `FurnaceLevel::on_changed` no-op（源 `setChanged` 只通知 LevelListener，服务端无效果；`te.data` 同步未建模）；
6. `ChestTileEntity::tick` 的 `checkNeighbors`（邻居箱子指针/大箱子合并）未移植（Rust `chest::tick` 既有简化）；`tile_event_open_count` 在 Rust 记录进 `pending_tile_events` → `ServerLevel::tick` 广播（源在 `level->tileEvent` 即广播，时点：Rust 先于 `level.tick()`/SetTime，源在 tickEntities 内——顺序等价）；
7. `NetherReactorTileEntity::tick` 未移植（源反应堆逻辑，如 `progress`/`trySpawnPigZombies` 等）→ `tick_tile_entities` 中 no-op；
8. `tickEntities` 中 `pendingRemovedEntities`/`_pendingPlayerRemovals`（玩家 16 tick 延迟 delete）/`entityIdLookup`/`entityRemoved` 监听未建模：Rust 分表 `retain(!removed)` + 玩家 `remove_entity` 即时移除（既有差异 PORT-NET-058）；
9. `ChunkSource::tick`：源 `RandomLevelSource::tick()`=false、`ChunkStorage::tick()` 默认空 → Rust 无对应调用（等价 no-op，无需代码）；
10. `ChestTileEntity::tick` 的 `playSound` 在服务端 `LevelListener::playSound` 默认空（ServerSideNetworkHandler 未覆写）→ `ChestLevel::play_sound` no-op。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `tick_tile_entities`（Furnace/Chest/Sign/NetherReactor 分派、!removed/has_chunk_at 条件、移除清理、回写）与源等价；
- [x] TileEvent 广播通道（`pending_tile_events` → `ServerLevel::tick`）；`tick_entities` 接线；
- [x] `furnace_no_drop` 建模（修正 PORT-NET-086 差异）；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-4：`tileEntities` tick + TileEvent 广播 + `ChunkSource::tick`（no-op）+ pendingRemoved 核查 |
| 实现 | `mc-world/src/level.rs`：字段 `pending_tile_events` / `furnace_no_drop`；`on_tile_remove` 61\|62 按 `furnace_no_drop` 抑制掉落；`Level::tick_entities` 末尾调 `tick_tile_entities`；`tick_tile_entities`（遍历 chunks/tile_entities 键 → 取出 TE → `!removed && has_chunk_at` → Furnace/Chest dispatch → `!removed` 回写，removed 丢弃）；`impl FurnaceLevel for Level`（`set_lit`：noDrop + set_tile(62/61) + set_data + te 恢复；`on_changed` no-op）；`impl ChestLevel for Level`（`is_chest_at`/`chest_at`/`tile_event_open_count` → `pending_tile_events`；`play_sound` no-op）；`mc-net/src/server_level.rs`：`ServerLevel::tick` 开头广播 `pending_tile_events` → `TileEventPacket` |
| 测试 | `mc-world` `golden_level` **32/32**（+1 `tick_tile_entities_runs_furnace_and_chest_and_removes_removed`：Furnace 铁矿+煤 → 61→62 点燃/煤消耗、lit_time=1 无燃料 → 62→61 熄灭且结果槽保留 + 不落物（noDrop）、Chest 80 tick → `pending_tile_events=[(2,63,2,1,1)]` + openness 1.0、removed TE 从 map 移除）；`mc-net --lib` **303/303**（+2：`tick_broadcasts_pending_tile_events`、`tick_entities_only_runs_tile_entity_ticks`）；`mc-world` `golden_tile_tick` 20/20；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) 源 `ChunkSource::tick` 无实际动作：`ChunkCache::tick` → `ChunkStorage::tick()`（默认空）+ `RandomLevelSource::tick()`（`return false`，RandomLevelSource.cpp:655-657）→ Rust 无需代码（登记等价 no-op）；(2) `FurnaceTile::noDrop` 静态标志 → Level 字段 `furnace_no_drop`（修正 PORT-NET-086 差异）；(3) `FurnaceTileEntity::tick` 的 `set_lit` 需在 `on_tile_remove` 抑制掉落，否则 61↔62 切换会掉落内容物；(4) `ChestTileEntity::tick` 每 80 tick `tileEvent(x,y,z,1,openCount)` → `TileEventPacket`，Rust 经 `pending_tile_events` 在 `ServerLevel::tick` 开头广播；(5) `pendingRemoved` 清理 Rust 已由 `tick_mobs`/`tick_item_entities`/`tick_primed_tnts`/`tick_falling_tiles` 的 `retain` + `remove_entity` 即时移除覆盖（`_pendingPlayerRemovals` 16 tick 延迟等为既有差异）；(6) Rust 无全局 `tileEntities` 列表 → 遍历 BTreeMap 键序（源插入序，差异登记）；(7) `NetherReactorTileEntity::tick` 未移植（no-op，差异登记） |
| 后续 | PORT-NET-116：阶段 4c（客户端联机接入：mc-client 连接/StartGame/ChunkData 应用到 Level）；`LiquidTileStatic::neighborChanged`→`setDynamic` + `LiquidTile::updateLiquid`（岩浆遇水）留后续卡 |

