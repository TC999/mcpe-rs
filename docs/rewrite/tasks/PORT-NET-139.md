---
id: PORT-NET-139
title: "ADR-002 阶段 4c 后续-22：LevelListener 多播注册表（Level::listeners + 事件广播接入）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level_listener.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/level_listener.rs
  - docs/rewrite/tasks/PORT-NET-139.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-138]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（用户剩余差异 4 的 LevelListener 多播部分）

源 `Level::_listeners`（Level.h:313，`std::vector<LevelListener*>`）多播注册表；既有 Rust 只把客户端渲染路径
以队列（`client_tile_changes`/`pending_tile_changes`/`pending_tile_events`/`tick_tile_changes`）等价。

## 1. 目标

1. 新模块 `mc-world::level_listener`：`trait LevelListener: Send`（`set_tiles_dirty`/`tile_changed`/`tile_brightness_changed`（默认转调）
   /`sky_color_changed`/`all_changed`/`take_picture`/`add_particle`/`play_sound`/`play_music`/`play_streaming_music`/
   `entity_added`/`entity_removed`/`level_event`/`tile_event`/`tile_entity_changed`）；
2. `Level`：`pub listeners: Vec<Box<dyn LevelListener + Send>>`；`add_listener` / `remove_listener(index)` / `listener_count`；
   事件方法 `send_tile_updated` / `set_tile_dirty` / `set_tiles_dirty` / `light_column_changed` / `play_sound` /
   `play_sound_entity(entity_id,...)` / `add_particle` / `level_event` / `tile_event` / `tile_entity_changed`；
3. 接入源事件点：
   - `set_tile` / `set_data` / `set_tile_and_data` 成功后：`send_tile_updated`（tileChanged）→ `tile_updated_neighbors`（源 `tileUpdated`：先监听者后邻居）；
     `set_data` 补齐 `tile_updated_neighbors`（源 `Level::setData` :607-622）；
   - `update_sky_darken`：值变化时 `sky_color_changed`；
   - `add_player` / `add_mob` / `add_primed_tnt` / `add_falling_tile` / `spawn_item`：`entity_added(id)`；
   - `tick_entities` 末尾：对 tick 前存在、tick 后不在/removed 的实体 `entity_removed(id)`（源 `Level::tickEntities` :1367-1375）；
   - `ChestLevel::tile_event_open_count`：`pending_tile_events.push` 后 `tile_event` 监听者广播；
   - `tile_entity_changed`：`hasChunkAt` → chunk.unsaved=true（markUnsaved 等价）+ 监听者；
4. 测试（`crates/mc-world/tests/level_listener.rs`，4 项）：
   - `tile_events_multicast_in_registration_order`：A/B 两个监听者按注册顺序收到 set_tile/set_data/set_tile_and_data 的 tile_changed；
     setTilesDirty/setTileDirty/lightColumnChanged 的区间（y0>y1 交换）；remove_listener 后仅剩监听者；
   - `sound_particle_level_event_and_tile_event_multicast`：sound/particle/levelEvent/tileEvent/tileEntityChanged 多播；
     `tile_brightness_changed` 默认转调 `tile_changed`；
   - `entity_added_and_removed_multicast`：spawn_item → entity_added；remove_entity 本身不广播；tick_entities 清理后 entity_removed；
   - `sky_color_changed_on_darken_change`。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | tileChanged 多播 | `set_tile(4,64,4,1)`（A/B 已注册） | 顺序 `A:tile_changed 4,64,4`、`B:tile_changed 4,64,4` | L1 |
| 2 | setData 监听 | `set_data(4,64,4,3)` | A/B 各收到 `tile_changed 4,64,4` | L1 |
| 3 | setTilesDirty/lightColumnChanged | 区间 / y0=70,y1=60 | A/B 各收到区间（灯列交换为 60..70） | L1 |
| 4 | removeListener | 移除 index 0 后再 set_tile | 仅 B 收到 | L1 |
| 5 | sound/particle/levelEvent/tileEvent/tileEntityChanged | 各调用一次 | A/B 按注册顺序收齐（参数逐字段一致） | L1 |
| 6 | entityAdded/Removed | spawn_item → remove_entity → tick_entities | add 后 A/B entity_added(id)；remove 后无广播；tick 后 A/B entity_removed(id) | L1 |
| 7 | skyColorChanged | time=18000 → update_sky_darken | A/B sky_color_changed | L1 |

## 3. 源行为笔记

- `LevelListener.h:12-48`：虚方法 setTilesDirty/tileChanged/tileBrightnessChanged(默认 tileChanged)/skyColorChanged/allChanged/takePicture/
  addParticle/playSound/playMusic/playStreamingMusic/entityAdded/entityRemoved/levelEvent/tileEvent/tileEntityChanged；
- `Level.cpp:660-664` sendTileUpdated → listeners tileChanged；`:667-670` tileUpdated = sendTileUpdated + updateNeighborsAt；
- `Level.cpp:681-691` setTileDirty/setTilesDirty → listeners setTilesDirty；`:672-679` lightColumnChanged → setTilesDirty；
- `Level.cpp:956-966` playSound(Entity*)/(x,y,z) → listeners playSound（Entity 分支 y - heightOffset）；
- `Level.cpp:968-981` levelEvent / tileEvent（先 Tile::triggerEvent 再 listeners）；`:994-1002` addParticle → listeners；
- `Level.cpp:1048-1059` entityAdded/entityRemoved → listeners；`:1004-1030` addEntity 末尾 entityAdded；`:1367-1375` tickEntities 清理 removed → entityRemoved；
- `Level.cpp:1074-1081` tileEntityChanged → markUnsaved + listeners；`:2200-2206` updateSkyDarken → skyColorChanged；
- `Level.cpp:1110-1116` addListener/removeListener（指针在 `_listeners` 向量查找）；
- `Level::setTile` / `setData` / `setTileAndData` → tileUpdated（Level.cpp:569-658）。

## 4. 映射设计

- `crates/mc-world/src/level_listener.rs`（新，lib.rs 登记）：trait 定义（实体/TE/玩家引用以 id/坐标表达；`+ Send` 保持 Level 可跨线程）；
- `crates/mc-world/src/level.rs`：字段 `listeners`；新方法块 PORT-NET-139（见 §1）；事件点广播（见 §1）；
- `crates/mc-world/tests/level_listener.rs`（新）：4 项测试；
- 差异登记：
  1. C++ 监听者以裸指针注册/移除（`removeListener(LevelListener*)`）；Rust 以 `Box<dyn LevelListener + Send>` 持有，
     移除按注册索引（`remove_listener(index)`）；
  2. 事件中 `Entity*`/`TileEntity*`/`Player*` 指针参数改为 entity id / 坐标（分表存储）；
  3. `Level::tileEvent` 的 `Tile::triggerEvent`（方块自定义触发，如箱子动画）仍由具体 TE/方块路径实现；`Level::tile_event` 只做监听者广播；
  4. 世界层现有调用点（set_tile/set_data/set_tile_and_data/update_sky_darken/add_*/tick_entities/chest tileEvent）已接；
     尚未有调用点的源事件（如 `Tile::addParticle`/`Level::playSound` 由方块/生物触发、`tileBrightnessChanged` 灯光变化、`allChanged`、
     `takePicture`、`playMusic`/`playStreamingMusic`、`levelEvent` 的其他调用者）只提供 API，未逐一接线；
  5. 客户端粒子/音效播放仍走既有 `Game.pending_sounds`/`SoundEngine` 路径（未改为注册一个 LevelListener 播放器）；
     客户端渲染脏区块仍走既有队列（保留等价）；
  6. `tickEntities` 清理的 `entityRemoved` 对所有 removed 实体广播（源对玩家仅在 `reallyRemoveIfPlayer` 时广播并移除；差异登记）；
  7. `set_data` 现在按源调用 `tile_updated_neighbors`（setTile 同）；既有测试均通过。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `LevelListener` trait + `Level` 注册表/事件方法/事件点广播；
- [x] 多播顺序、事件参数、remove_listener、entity add/remove、sky 变化测试全绿；
- [x] 全量回归（mc-world/mc-net/mc-client）通过；fmt/clippy/golden 通过；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-22：LevelListener 多播注册表 |
| 实现 | `mc-world::level_listener`（新 trait）；`Level.listeners` + `add_listener/remove_listener/listener_count` + 事件方法；set_tile/set_data/set_tile_and_data/update_sky_darken/add_*/tick_entities/chest tileEvent 接线 |
| 测试 | `mc-world --test level_listener` **4/4**；`cargo test -j 2 -p mc-world -p mc-net -p mc-client` 全绿（exit 0）；`mc-client --lib` 80/80 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 差异 4 的 tickEntities 单表插入序 / MultiPlayerLevel::reEntries / 实体攻击交互；差异 5 |
