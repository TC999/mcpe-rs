---
id: PORT-NET-084
title: "阶段 3 差异收敛：Level 运行时 TileEntity（get/set/remove + EntityTile 懒创建）+ 双端 SignUpdate + 客户端 TileEvent（Chest openCount）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/tile_entity/mod.rs
  - crates/mc-world/src/storage/entities_dat.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-084.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-083, PORT-WORLD-030, PORT-WORLD-031, PORT-WORLD-043]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-083 登记的差异：「Level 无运行时 TileEntity 存储 → 双端 SignUpdate / 客户端 TileEvent 为差异 no-op」。

1. `Level::getTileEntity` / `Level::setTileEntity` / `Level::removeTileEntity`（Level.cpp:1729-1776）与
   `LevelChunk::getTileEntity` 懒创建（LevelChunk.cpp:546-565）、`LevelChunk::setTileEntity`（:598-610）；
2. `Tile::isEntityTile` 与 `EntityTile::newTileEntity()` 各子类默认构造（EntityTile.cpp:6-25；Tile.cpp:205-263）；
3. 服务端 `handle(SignUpdatePacket*)`（ServerSideNetworkHandler.cpp:645-660）与
   客户端 `handle(SignUpdatePacket*)`（ClientSideNetworkHandler.cpp:892-907）真实更新 Sign messages；
4. 客户端 `handle(TileEventPacket*)`（ClientSideNetworkHandler.cpp:447-450）→ `Level::tileEvent`（Level.cpp:974-981）
   → `EntityTile::triggerEvent`（EntityTile.cpp:18-25）→ `ChestTileEntity::triggerEvent`（ChestTileEntity.cpp:215-220）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| get_tile_entity（不可变） | 无区块 / 非 EntityTile / 未存 TE | None（不可变查询不懒创建，差异登记） | L1 |
| get_tile_entity_mut：无区块 | — | None | L1 |
| get_tile_entity_mut：地图未存 TE、非 EntityTile | tile=1 或 tile=0 | None（不创建） | L1 |
| get_tile_entity_mut：地图未存 TE、EntityTile | tile=63（sign） | 懒创建 SignTileEntity（editable=true）、坐标=(3,64,2)、clear_removed、写入区块局部 map `(x&15,y,z&15)` | L1 |
| get_tile_entity_mut：已存在 | 已有 Sign messages="hello" | 返回已有实例（不覆盖） | L1 |
| get_tile_entity_mut：y 越界 | y=-1 | None | L1 |
| set_tile_entity：removed TE | `base.removed=true` | false（源 `!te || te.isRemoved() → return`） | L1 |
| set_tile_entity：非 EntityTile 位置 | tile=1 / tile=0 / y 越界 | false（坐标已设置；源 LevelChunk::setTileEntity 先 setLevelAndPos 再 LOGW return） | L1 |
| set_tile_entity：EntityTile 位置 | tile=54（chest）正常 TE | true：坐标=(1,64,2)、removed=false（clearRemoved）、插入 map `(1,64,2)`（局部） | L1 |
| set_tile_entity：无区块 | — | false（差异：源推入全局 tileEntities 列表） | L1 |
| remove_tile_entity | 已存 TE | 返回被移除项并从 map 移除；再 get 不可变 None；再次 get_mut（EntityTile）重新懒创建新实例 | L1 |
| remove_tile_entity：无区块 / 未存 | — | None | L1 |
| EntityTile 判定 | 54/61/62/63/68/247 | is_entity_tile=true；其它 false | L1 |
| 服务端 SignUpdate：level 缺失 | — | **仍** `send_except(SignUpdate, source)`（源 :646 先于 level 判空），无 TE 更新 | L1 |
| 服务端 SignUpdate：sign 方块、无 TE | (1,64,2) tile=63、packet lines=A/B/C/D | redistribute + 懒创建 editable Sign → messages=A/B/C/D | L1 |
| 服务端 SignUpdate：不可编辑 sign | editable=false | 不更新 messages；仍 redistribute | L1 |
| 服务端 SignUpdate：非 EntityTile 位置 | tile=0 | 不创建 TE（无状态变化）；仍 redistribute | L1 |
| 客户端 SignUpdate：level 缺失 | — | 无动作（不创建 TE） | L1 |
| 客户端 SignUpdate：sign 方块、无 TE | tile=63 | 懒创建 editable Sign → messages=lines（不截断，源同） | L1 |
| 客户端 SignUpdate：不可编辑 sign | editable=false | messages 保持原值 | L1 |
| 客户端 SignUpdate：非 EntityTile 位置 | tile=0 | 不创建 TE | L1 |
| 客户端 TileEvent：chest + Chest TE | tile=54、b0=1(EVENT_SET_OPEN_COUNT)、b1=3 | `chest.open_count = 3` | L1 |
| 客户端 TileEvent：b0 != 1 | b0=2、b1=9 | open_count 不变（3） | L1 |
| 客户端 TileEvent：非 EntityTile 位置（即便 map 中有强行塞入的 Chest TE） | tile=1 | 不触发（open_count 保持 0；源 Tile::triggerEvent 基类空） | L1 |
| 客户端 TileEvent：level 缺失 | — | 无动作 | L1 |
| 端到端 | 登录；两端放 sign(63)、chest(54)；server→client SignUpdate+TileEvent(1,2)；client→server SignUpdate | client sign messages=A.. 且 chest open_count=2；server sign messages=W..（懒创建） | L1 |

## 3. 源行为笔记

- `Level::getTileEntity(x,y,z)`（Level.cpp:1729-1742）：`lc = getChunk(x>>4, z>>4); if (!lc) NULL; lc->getTileEntity(x&15, y, z&15)`；未命中查 `pendingTileEntities`。
- `LevelChunk::getTileEntity(x,y,z)`（LevelChunk.cpp:546-565）：map 未命中 → `t = getTile; t<=0 || !isEntityTile[t] → NULL`；否则 `((EntityTile*)Tile::tiles[t])->newTileEntity()` → `level->setTileEntity(xt+x, y, zt+z, te)` → 再取。
- `Level::setTileEntity`（Level.cpp:1744-1759）：`!te || te->isRemoved() → return`；`updatingTileEntities` → 暂存；否则 `tileEntities.push_back(te)`；有区块 → `lc->setTileEntity(x&15,y,z&15,te)`。
- `LevelChunk::setTileEntity`（LevelChunk.cpp:598-610）：`te->setLevelAndPos(level, xt+x, y, zt+z)`（设坐标）；`t = getTile; t==0 || !isEntityTile[t] → LOGW return`；`te->clearRemoved(); tileEntities.insert(pos, te)`。
- `Level::removeTileEntity`（Level.cpp:1761-1776）：取 te；updating → `te->setRemoved()` + 移出 pending；否则区块 `removeTileEntity(x&15,y,z&15)` + 从 pending/tileEntities 移除并 delete。
- `EntityTile`（EntityTile.cpp:6-25）：`onPlace → level->setTileEntity(x,y,z,newTileEntity())`；`onRemove → level->removeTileEntity(x,y,z)`；`triggerEvent → super::triggerEvent; te = level->getTileEntity(x,y,z); if (te) te->triggerEvent(b0,b1)`。
- `Tile::isEntityTile` 置位（EntityTile.cpp:27-36 构造）哪些 id：ChestTile 54、FurnaceTile 61/62、SignTile 63、wallSign 68、NetherReactor 247（Tile.cpp:205-263）。
- `ChestTileEntity::triggerEvent(b0,b1)`（ChestTileEntity.cpp:215-220）：`b0 == ChestTile::EVENT_SET_OPEN_COUNT(1) → openCount = b1`；Furnace/Sign/NetherReactor/`TileEntity` 基类（TileEntity.cpp:160）未覆写 → 空。
- `Level::tileEvent(x,y,z,b0,b1)`（Level.cpp:974-981）：`t = getTile; if (t > 0) Tile::tiles[t]->triggerEvent(this,x,y,z,b0,b1);` 然后遍历 `_listeners[i]->tileEvent(...)`。
- 服务端 SignUpdate（ServerSideNetworkHandler.cpp:645-660）：`redistributePacket(packet, source); if (!level) return; te = level->getTileEntity(x,y,z); if (isType(te, Sign)) { ste = ...; if (ste->isEditable()) for i: ste->messages[i] = packet->lines[i]; }`。
- 客户端 SignUpdate（ClientSideNetworkHandler.cpp:892-907）：同上无 redistribute。
- `EntityTile::newTileEntity()` 各子类：ChestTile→`new ChestTileEntity()`、FurnaceTile→`new FurnaceTileEntity()`、SignTile→`new SignTileEntity()`、NetherReactor→`new NetherReactorTileEntity()`（对应 Rust 默认构造）。
- `SignTileEntity::isEditable()`（SignTileEntity.h/.cpp:41-47）：构造 editable=true；load 后 false（PORT-WORLD-031）。

## 4. 映射设计

- `crates/mc-world/src/storage/entities_dat.rs`：`StoredTileEntity` 新增 `base/base_mut/is_removed/clear_removed/set_pos`（源 TileEntity 基座访问；PORT-NET-084 运行时 TE API）。
- `crates/mc-world/src/tile_entity/mod.rs`：`is_entity_tile(tile)`（54/61/62/63/68/247，源 Tile.cpp EntityTile 子类 + EntityTile.cpp:30/35）；`new_tile_entity_for_tile(tile)`（Chest/Furnace/Sign/NetherReactor 默认构造，= `newTileEntity()` 各覆写）。
- `crates/mc-world/src/level.rs`：
  - `get_tile_entity(&self,x,y,z) -> Option<&StoredTileEntity>`：区块 map 查找（不可变版本不懒创建，差异登记）；
  - `get_tile_entity_mut(&mut self,x,y,z) -> Option<&mut StoredTileEntity>`：区块 → map 命中返回；未命中且 tile 为 EntityTile → 懒创建（`new_tile_entity_for_tile` + set_pos + clear_removed + 插入局部 map）；tile 0/非 EntityTile/y 越界 → None；
  - `set_tile_entity(&mut self,x,y,z, te) -> bool`：removed 拒绝；无区块 false；set_pos；非 EntityTile/y 越界 false（坐标已设，同源）；clear_removed + 插入；
  - `remove_tile_entity(&mut self,x,y,z) -> Option<StoredTileEntity>`：区块 map remove。
- `crates/mc-net/src/server_handler.rs`：`handle_sign_update` 参数改 `Option<&mut Level>`；`redistribute` 后 `get_tile_entity_mut` → `StoredTileEntity::Sign` & `is_editable` → 写 `messages[i] = packet.lines[i].clone()`；适配器 `as_deref_mut`。
- `crates/mc-net/src/client_handler.rs`：`handle_sign_update` 同上（无 redistribute）；`handle_tile_event`：level? → `t = get_tile`; `t>0 && is_entity_tile(t)` → `get_tile_entity_mut`（懒创建）→ `Chest` → `trigger_event(b0,b1)`；其它 TE 无覆写 → 不动。
- 差异（登记）：
  1. `get_tile_entity` 不可变版本不懒创建（源 `Level::getTileEntity` 总是经 `LevelChunk::getTileEntity` 懒创建）；handler 路径使用 `get_tile_entity_mut` 复刻懒创建；
  2. 无 `pendingTileEntities`、全局 `tileEntities` 列表、`updatingTileEntities` 暂存队列：无区块 `set_tile_entity` 返回 false（源推入全局列表、坐标仅在 chunk 路径设置）；`remove_tile_entity` 仅移除区块 map 项（源更新列表/delete 语义）；
  3. `TileEntity::isType(te, Sign)` 以 `StoredTileEntity` 枚举匹配表达；
  4. `tileEvent` 末尾 listeners 循环未建模（Rust Level 无 LevelListener 注册，headless）；`Tile::triggerEvent` 仅 EntityTile 有覆写（源同）；
  5. EntityTile 的方块放置/破坏钩子（`EntityTile::onPlace → setTileEntity`、`onRemove → removeTileEntity`）未接入 `Level::set_tile`（既有无 Tile::onPlace/onRemove 差异）；TE 增删目前仅经 `Level::{set,remove}_tile_entity` 与懒创建；
  6. 源基于区块 `LevelChunk::tileEntities` 的惰性创建在 `get_tile_entity_mut` 中复刻；不可变 get 仅查 map。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level` TE API：不可变查 / 可变懒创建（sign、非 EntityTile、无区块、y 越界）/ set（removed 拒绝、非 EntityTile 拒绝但坐标已设、正常插入坐标+clearRemoved）/ remove（返回被移除项、再次懒创建新实例）
- [x] `is_entity_tile` 覆盖 54/61/62/63/68/247；`new_tile_entity_for_tile` 生成对应默认 TE
- [x] 服务端 SignUpdate：level 缺失仍 redistribute；sign 懒创建 editable 更新；不可编辑不更新；非 EntityTile 不创建
- [x] 客户端 SignUpdate：同上（无 redistribute），level 缺失无动作
- [x] 客户端 TileEvent：chest open_count（b0==1）、b0!=1 不变、非 EntityTile 不触发（即使有 TE）、level 缺失无动作
- [x] 端到端：server→client SignUpdate+TileEvent、client→server SignUpdate
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：运行时 TileEntity + SignUpdate（双端）+ TileEvent（Chest openCount） |
| 测试 | `golden_level` **26/26**（新增 `level_tile_entity_lazy_create_set_and_remove`）；`mc-net --lib` **262/262**（新增 2：`client_sign_update_and_tile_event_apply_to_tile_entities`、`server_sign_update_updates_editable_sign_messages`）；`raknet_instance_handlers` **32/32**（新增 `sign_update_and_tile_event_after_login`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源 `LevelChunk::getTileEntity` 对 EntityTile **懒创建** TileEntity（sign=63/68 无 TE 时创建 editable=true 的 Sign），因此 SignUpdate 在仅有 sign 方块、无存档 TE 时也会创建并写 messages——Rust 以 `get_tile_entity_mut` 复刻；(2) `LevelChunk::setTileEntity` 先 `setLevelAndPos` 再校验 EntityTile（非 EntityTile 时坐标已改但返回）；(3) `Level::setTileEntity` 入口拒绝 `isRemoved()` 的 TE；(4) EntityTile 子类 id = 54/61/62/63/68/247（Tile.cpp）；(5) 仅 ChestTileEntity 覆写 `triggerEvent`（b0==1 → openCount=b1），Furnace/Sign/NetherReactor 基类空；(6) `Level::tileEvent` 对任意 t>0 调 `Tile::triggerEvent`，非 EntityTile 基类空。 |
| 后续 | PORT-NET-085：继续差异收敛（EntityTile onPlace/onRemove 接入方块放置/破坏、Explosion、ContainerMenu/GUI、Painting/FallingTile/Arrow/TNT/Egg/Snowball、StartGame 平台层）或 ADR-002 阶段 4 |