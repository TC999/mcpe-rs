---
id: PORT-NET-085
title: "阶段 3 差异收敛：EntityTile onPlace/onRemove 钩子接入 Level::set_tile / set_tile_and_data（TE 随方块放置/破坏自动创建/移除）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-net/src/client_handler.rs
  - docs/rewrite/tasks/PORT-NET-085.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-084, PORT-WORLD-030]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-084 登记的差异 5：「EntityTile 的方块放置/破坏钩子（onPlace/onRemove）未接入 Level::set_tile」。

源路径：
- `Level::setTile`（Level.cpp:643-650）→ `LevelChunk::setTile`（LevelChunk.cpp:106-142）：
  `blocks` 写入后 `old != 0 → Tile::tiles[old]->onRemove(level, xOffs, y, zOffs)`（无客户端分支）；
  末尾 `tile != 0 && !level->isClientSide → Tile::tiles[tile]->onPlace(level, xOffs, y, zOffs)`；
- `Level::setTileAndData`（Level.cpp:652-658）→ `LevelChunk::setTileAndData`（LevelChunk.cpp:59-102）：
  `old != 0`：`!isClientSide → old->onRemove`；`isClientSide && old != tile && isEntityTile[old] → removeTileEntity`；
  末尾 `!isClientSide && tile != 0 → tile->onPlace`；
- `EntityTile::onPlace`（EntityTile.cpp:6-10）：`super::onPlace`（Tile 基类空，Tile.h:286）+
  `level->setTileEntity(x, y, z, newTileEntity())`；
- `EntityTile::onRemove`（:12-16）：`super::onRemove`（Tile.h:287 空）+ `level->removeTileEntity(x, y, z)`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| set_tile：放置 chest(54) | 服务端（is_client_side=false） | 自动创建 ChestTileEntity：类型 CHEST、坐标=(1,64,2)、removed=false、在区块局部 map `(1,64,2)` | L1 |
| set_tile：放置后移除为 0 | set_tile(1,64,2,0) | old 为 EntityTile → onRemove → TE 移除（get None） | L1 |
| set_tile：chest → stone(1) | set_tile(1,64,2,1) | old EntityTile → onRemove → TE 移除 | L1 |
| set_tile：同值 | set_tile(2,64,2,54) 已放置且手工 open_count=7 | 返回 false；不触发 onRemove/onPlace；TE 保留 open_count=7 | L1 |
| set_tile：客户端放置 sign(63) | is_client_side=true | 返回 true；**不**创建 TE（源 :135-136 !isClientSide） | L1 |
| set_tile：客户端移除 EntityTile | is_client_side=true，set_tile(5,64,2,0) | old EntityTile → onRemove 仍执行 → TE 移除（源 setTile 无客户端分支） | L1 |
| set_tile_and_data：服务端 chest(54,0) | set_tile_and_data | 创建 Chest TE | L1 |
| set_tile_and_data：服务端 chest → furnace(61,2) | 替换 | old Chest TE 移除；新 Furnace TE 创建 | L1 |
| set_tile_and_data：服务端 furnace → 0 | set_tile_and_data(6,64,2,0,0) | old Furnace TE 移除；TE None | L1 |
| set_tile_and_data：客户端放置 sign(63,0) | is_client_side=true | 不创建 TE（get None） | L1 |
| set_tile_and_data：客户端 old EntityTile 变更 | 服务端先创建 Sign TE，客户端 set_tile_and_data 换为 chest(54) | old!=new && isEntityTile[old] → removeTileEntity；新方块不创建 TE（get None） | L1 |
| 既有 TE 测试适配 | set_tile(sign) 现在自动创建 TE | 修订测试：set_tile 后 TE 存在；移除 TE 后 `get_tile_entity_mut` 仍可懒创建（PORT-NET-084 语义保留） | L1 |
| 客户端 SignUpdate 测试适配 | set_tile(63) 自动创建 editable Sign | level 缺失时 messages 保持空（不再断言 TE 不存在） | L1 |

## 3. 源行为笔记

- `LevelChunk::setTile`（LevelChunk.cpp:106-142）：`old = blocks[..]; if (old == tile_) return false; blocks[..] = tile;` →
  `if (old != 0) Tile::tiles[old]->onRemove(level, xOffs, y, zOffs);` → `data.set(x,y,z,0)` → 高度/光照 →
  `if (tile_ != 0) { if (!level->isClientSide) Tile::tiles[tile_]->onPlace(...); }` → `unsaved/updateMap`。
- `LevelChunk::setTileAndData`（LevelChunk.cpp:59-102）：同写方块后：`if (old != 0) { if (!isClientSide) old->onRemove; else if (old != tile && isEntityTile[old]) removeTileEntity; }`；末尾 `if (!isClientSide && tile != 0) tile->onPlace`。
- `EntityTile::onPlace`（EntityTile.cpp:6-10）：`super::onPlace` + `level->setTileEntity(x,y,z, newTileEntity())`。
- `EntityTile::onRemove`（:12-16）：`super::onRemove` + `level->removeTileEntity(x,y,z)`。
- `Tile::onPlace/onRemove` 基类为空（Tile.h:286-287）；EntityTile 子类（ChestTile/FurnaceTile/SignTile/NetherReactor）的 `newTileEntity()` 返回各自默认 TE。
- `EntityTile` id：54（Chest）、61/62（Furnace/FurnaceLit）、63（Sign）、68（wallSign）、247（NetherReactor）。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：
  - `set_tile`：先 `old = get_tile(x,y,z)`；`set_tile_no_update` 返回 false → 不触发钩子（同源返回 false）；为 true 时：
    - `old != 0 && is_entity_tile(old)` → `remove_tile_entity(x,y,z)`（old->onRemove 的 EntityTile 子集）；
    - `on_block_changed`；
    - `new_tile != 0 && !is_client_side && is_entity_tile(new_tile)` → `new_tile_entity_for_tile` → `set_tile_entity`（onPlace 的 EntityTile 子集）；
  - `set_tile_and_data`：记录 `old`；写 blocks/data/unsaved/mark_update 后：
    - `old != 0`：`!is_client_side` → `is_entity_tile(old)` 则 remove；`is_client_side` → `old != new && is_entity_tile(old)` 则 remove；
    - `on_block_changed`；
    - `!is_client_side && new != 0 && is_entity_tile(new)` → 创建 TE。
- 差异（登记）：
  1. 仅建模 **EntityTile 基类钩子**；其它 Tile 子类的 onPlace/onRemove 未移植：`ChestTile::onRemove`（服务端把箱内物品按随机偏移/pow 掉落为 ItemEntity，ChestTile.cpp:241-276）、`ChestTile::onPlace` 的 `recalcLockDir`（:32-38）、`FurnaceTile::onPlace` 的 `recalcLockDir` 与点亮的 `setTileEntity/clearRemoved` 切换（FurnaceTile.cpp:27-31, 95-115）、其它 Tile 覆写；
  2. `setTileAndData` 的 heightmap/lightGaps 细节与 `setTile` 的 heightmap 调整既有差异未在本卡扩展（`on_block_changed` 近似）；
  3. 源无区块/相同方块在 `set_tile_no_update`/`set_tile_and_data` 提前返回 false（不触发钩子）；Rust 保持同顺序；
  4. 源 `Tile::tiles[old]->onRemove` 对任意 old != 0 调用；Rust 基类为空，仅 entity tile 有可观测效果（其它子类未移植见差异 1）；
  5. `set_tile_and_data` 客户端分支 `old != tile` 的判定按源（:73）实现；源客户端 `setTile`（非 AndData）无客户端分支，Rust 同；
  6. 相邻方块通知/`updateNeighborsAt` 未建模（既有差异）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] set_tile 放置 EntityTile（chest/sign/furnace 等）自动创建对应 TE（坐标、类型、入 map）
- [x] set_tile old EntityTile（换方块/置 0）自动移除 TE；同值返回 false 不触发钩子
- [x] set_tile 客户端：不创建 TE（onPlace 跳过），old EntityTile 仍移除 TE
- [x] set_tile_and_data 服务端：old 移除、new 创建（chest→furnace→0）
- [x] set_tile_and_data 客户端：new 不创建；old EntityTile 变更时移除
- [x] 既有 PORT-NET-084 测试适配（TE 随 set_tile 自动创建；移除后懒创建仍覆盖）；客户端 sign 测试适配
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：EntityTile onPlace/onRemove 钩子接入 Level::set_tile / set_tile_and_data |
| 测试 | `golden_level` **27/27**（新增 `level_set_tile_entity_hooks_follow_source`；修订 `level_tile_entity_lazy_create_set_and_remove`：set_tile 自动创建 TE + 移除后懒创建仍覆盖）；`mc-net --lib` **262/262**（`client_sign_update_and_tile_event_apply_to_tile_entities` 适配 set_tile 自动创建 editable Sign，期望未放宽）；`raknet_instance_handlers` **32/32**；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源钩子在 `LevelChunk::setTile/setTileAndData` 内：setTile 的 old onRemove 无客户端分支，new onPlace 仅在 `!isClientSide`；setTileAndData 客户端仅 `old != tile && isEntityTile[old]` 时 removeTileEntity、从不 onPlace；(2) `EntityTile::onPlace` → `level->setTileEntity(x,y,z,newTileEntity())` 意味着放置 chest/sign/furnace 方块即自动生成 TE（不再需要显式 set_tile_entity）；(3) 同值 set_tile 返回 false 不触发钩子（TE 手工状态保留）；(4) 原 084 测试中「set_tile 后无 TE、靠 SignUpdate 懒创建」的场景在钩子接入后改为「set_tile 已建 TE；移除后仍可懒创建」——期望未放宽，覆盖更贴近源。 |
| 后续 | PORT-NET-086：继续差异收敛（ChestTile::onRemove 掉落箱内物、FurnaceTile onPlace/recalcLockDir/lit 切换、Explosion、ContainerMenu/GUI、Painting/FallingTile/Arrow/TNT/Egg/Snowball、StartGame 平台层）或 ADR-002 阶段 4 |