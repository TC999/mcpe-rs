---
id: PORT-NET-072
title: "阶段 3 接线：服务端 RemoveBlock 处理（swing + setTile/UpdateBlock 广播 + Tile::playerDestroy 掉落链）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_drop.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_tile_drop.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-072.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-010, PORT-WORLD-007, PORT-WORLD-024, PORT-WORLD-025, PORT-WORLD-028, PORT-NET-071]
equivalence: L1
estimate: 1d
---

## 1. 目标

ADR-002 阶段 3：`ServerSideNetworkHandler::handle(const RakNetGUID& source, RemoveBlockPacket* packet)`（ServerSideNetworkHandler.cpp:343-367）：

- `if (!level) return;`
- `Player* player = getPlayer(source); if (!player) return;`
- `player->swing();`
- `int oldId = level->getTile(x, y, z); int data = level->getData(x, y, z); Tile* oldTile = Tile::tiles[oldId];`
- `bool changed = level->setTile(x, y, z, 0);`
- `if (oldTile != NULL && changed) {`
  - `level->playSound(x + 0.5f, y + 0.5f, z + 0.5f, oldTile->soundType->getBreakSound(), (volume + 1) / 2, pitch * 0.8f);`
  - `if (minecraft->gameMode->isSurvivalType() && player->canDestroy(oldTile)) oldTile->playerDestroy(level, player, x, y, z, data);`
  - `oldTile->destroy(level, x, y, z, data);`
- `}`

同时移植 `Tile::playerDestroy` → `spawnResources` → `getResourceCount` / `getResource` / `getSpawnResourcesAuxValue` 及子类覆写（掉落链，源 Tile.cpp:455-489、587-595、642-646、699-702 等）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_remove_block(None, ...)` | 无动作（源 :344） | L1 |
| player 未命中 | source 无对应 owner | 无动作、不 swing（源 :346-347） | L1 |
| 命中 · 方块变化 | 有方块、chunk 已加载 | `player.mob.swing()`（swinging=true, swing_time=-1）；`set_tile(0)`；`tileChanged` → `send_all(UpdateBlockPacket{x,y,z,0,0})` | L1 |
| 方块未变化（空气） | `oldId=0` / 同值 | `changed=false`：不广播、不进入掉落/销毁（仍先 swing，源 :349 在 setTile 前） | L1 |
| 生存 + canDestroy | `is_creative=false`、dirt（DIRT always_destroyable） | `playerDestroy`：掉落 dirt ItemEntity（count=1、aux=0、throw_time=10，位置 ∈ 方块坐标 + [0.15, 0.85)） | L1 |
| 生存 + 不可破坏 | stone（STONE always_destroyable=false）+ 空手 | `canDestroy=false` → 无掉落；方块仍被清掉并广播 | L1 |
| 创造模式 | `is_creative=true` | 只清方块 + 广播，不调用 playerDestroy（`isSurvivalType=false`） | L1 |
| 掉落表默认 | 任意未覆写方块 id | `getResourceCount=1`、`getResource=id`、aux=0 | L1 |
| GrassTile(2) | data 任意 | resource → `Tile::dirt->getResource(0)` = 3 | L1 |
| TallGrass(31) | spawnResources | `nextInt(8)==0` → seeds_wheat(39) 否则 -1 | L1 |
| TallGrass(31) + shears | `playerDestroy(... selected=103)` | `popResource(Tile::tallgrass=31, 1, data)` | L1 |
| LeafTile(18/254) | spawnResources | `nextInt(20)==0` → sapling(6) aux=`data&3`；`(data&3)==0 && nextInt(200)==0` → apple(4) | L1 |
| LeafTile(18/254) + shears | `playerDestroy(... selected=103)` | `popResource(leaves=18, 1, data&3)` | L1 |
| CropTile(59) | data=7 | wheat(40) ×1 + 最多 3 seeds_wheat(39)；data≠7 无 wheat | L1 |
| StemTile(105) | data=15 | 基类 getResource=-1 → 无基础掉落；3 次 seeds_melon(106) | L1 |
| BedTile(26) | spawnResources | head piece(`data&8`) → 无掉落；否则 bed(99) ×1 | L1 |
| DoorTile(64/71) | data 高位 | `data&8` → 无掉落；否则 door_wood(68)/door_iron(74) | L1 |
| 其它覆写 | Furnace(61/62)→61、LightGem(89)→2+nextInt(3) 个 yellowDust(92)、Melon(103)→3+nextInt(5) 个 melon(104)、Slab(43)→2×half(44) / SlabHalf(44)→1×44、CoalOre(16)→coal(7)、EmeraldOre(56)→emerald(8)、LapisOre(21)→4+nextInt(5) 个 dye_powder(95) aux=BLUE(4) | 见左 | L1 |
| aux 值覆写 | Cloth(35)/StoneBrickSmooth(98)/Quartz(155)/TreeTrunk(17) → data；Leaf/Sapling → data&3；Slab → data&7；LapisOre → 4 | `getSpawnResourcesAuxValue` | L1 |
| 客户端 level | `is_client_side=true` | `spawnResources`/`popResource`/`playerDestroy` 均无掉落 | L1 |
| drop 的 throwTime | 任意掉落 | 新 ItemEntity `throw_time = 10`（源 spawnResources:468 / popResource:487） | L1 |
| 适配器转发 | `ServerNetworkCallback::handle_remove_block` | 转发 handler（level/sink/is_creative/event_random） | L1 |
| 端到端 | 登录 + Ready 后 client 发 RemoveBlock(dirt) | 服务端方块→0、掉落 dirt、广播 UpdateBlock；玩家 swing | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(RemoveBlockPacket*)`（:343-367）；`player->swing()` → `Mob::swing()`（Mob.cpp:1094-1099）。
- `Level::setTile`（Level.cpp:643-650）→ `tileUpdated` → `sendTileUpdated` → `ServerSideNetworkHandler::tileChanged`（:43-52）：`UpdateBlockPacket(x,y,z,getTile,getData)` 广播（`rakPeer->Send(..., UNREACHABLE_ALL, true)`）。
- `Player::canDestroy(Tile*)`（Player.cpp:563-565）→ `inventory->canDestroy(tile)`（Inventory.cpp:307-314）。
- `Tile::playerDestroy`（Tile.cpp:642-646）→ `spawnResources(level,x,y,z,data)`（odds=1）；`TallGrass::playerDestroy`（TallGrass.cpp:45-55）、`LeafTile::playerDestroy`（LeafTile.h:145-155）；其余覆写 `spawnResources`：`LeafTile`（LeafTile.h:165-177，不调基类）、`CropTile`（CropTile.cpp:81-98）、`StemTile`（StemTile.cpp:130-144，0.6.1 仅 melonStem=105）、`BedTile`（BedTile.cpp:189-194）。
- 基类 `spawnResources`（Tile.cpp:455-471）：`if (level->isClientSide) return; count = getResourceCount(&level->random); for i: if (nextFloat() > odds) continue; type = getResource(data, &level->random); if type<=0 continue; xo/yo/zo = nextFloat()*0.7+0.15; new ItemEntity(x+xo,..., ItemInstance(type,1,getSpawnResourcesAuxValue(data))); item->throwTime=10; level->addEntity(item);`
- `Tile::popResource`（Tile.cpp:478-489）：`if (level->isClientSide || levelData.getGameType() == Creative) return;` + 随机偏移 + `throwTime=10`；被 LeafTile/CropTile/StemTile/BedTile/TallGrass/LeafTile::playerDestroy 使用。
- `getResourceCount`（Tile.cpp:587-590 默认 1；LeafTile.h:157-159；OreTile.h:27-30 lapis 4+nextInt(5)；StoneSlabTile.cpp:108-112 full→2；Crop/Stem 1；LightGemTile.cpp:8-10；MelonTile.cpp:24-26）。
- `getResource`（Tile.cpp:592-595 默认 id；GrassTile.cpp:52-54；TallGrass.cpp:38-43；CropTile.cpp:100-105；StemTile.cpp:146-148；DoorTile.cpp:191-195；BedTile.cpp:158-163；FurnaceTile.cpp:22-25；LightGemTile.cpp:12-14；MelonTile.cpp:20-22；StoneSlabTile.cpp:104-106；OreTile.h:20-25；LeafTile.h:161-163）。
- `getSpawnResourcesAuxValue`（Tile.cpp:699-702 默认 0；ClothTile.h:37-39；MultiTextureTile.h:31-33；QuartzBlockTile.h:58-60；Sapling.h:127-129；LeafTile.h:196-198；OreTile.h:34-38；StoneSlabTile.cpp:153-155；TreeTile.h:62-64）。
- `Tile::destroy` 基类空（Tile.cpp:492-494）；子类覆写仅 `StairTile`（委托 base，空）与 `TntTile`（`data & EXPLODE_BIT(1)` 生成 PrimedTnt + 音效，TntTile.h:47-55）。
- 物品 id：apple=4、coal=7、emerald=8、seeds_wheat=39、wheat=40、door_wood=68、door_iron=74、yellowDust=92、dye_powder=95、bed=99、shears=103、melon=104、seeds_melon=106（Item.cpp 初始化）。

## 4. 映射设计

- 新增 `crates/mc-world/src/tile_drop.rs`（`lib.rs` 导出 `pub mod tile_drop`）：
  - 常量（物品 id/方块 id/数据位）；
  - `resource_count(tile_id, random)`、`resource(tile_id, data, random)`、`spawn_resources_aux_value(tile_id, data)`；
  - `spawn_resources(level, tile_id, x, y, z, data, odds, random)` 按 tile_id 分派覆写；内部 `spawn_resources_base` 对应基类；`pop_resource` 对应 Tile::popResource（用 `level.spawn_item(...)` + `throw_time = 10`）；
  - `player_destroy(level, tile_id, x, y, z, data, selected_item_id, random)`：TallGrass/LeafTile 的 shears 分支 + 基类回退。
- `crates/mc-net/src/server_handler.rs`：
  - `ServerSideNetworkHandler::handle_remove_block(level, source, packet, sink, is_creative, random)`：level/player 守卫 → `mob.swing()` → `old_id/data/old_tile` → `set_tile(0)` → 若 changed 调 `tile_changed` 广播 → 若 `old_tile.is_some() && changed`：`!is_creative && inventory.can_destroy(old_id)` 时取 `get_selected().map(id)` 调 `tile_drop::player_destroy`；
  - `ServerNetworkCallback` 实现 `NetEventCallback::handle_remove_block`（传 `is_creative` 与 `event_random`）。
- 差异（登记）：
  1. 源 `level->playSound(x+0.5, ..., oldTile->soundType->getBreakSound(), ...)`：服务端 `LevelListener::playSound` 默认空（ServerSideNetworkHandler 未覆写），Rust 无 listener 机制且 `SoundType` 表未移植 → no-op。
  2. `Tile::destroy`：基类空；仅 TntTile 覆写有副作用（`data & 1` → PrimedTnt + 音效），PrimedTnt 未移植 → 差异；RemoveBlock 正常路径 data 通常为 0。StairTile 委托空 base → 无行为。
  3. `setTile → tileChanged` 监听：Rust Level 无 `_listeners`，handler 在 `set_tile` 成功后显式调用 `self.tile_changed`（广播顺序等价：先 UpdateBlock、后掉落）。
  4. `isSurvivalType()`：Rust GameMode 仅 `creative` 布尔 → `!is_creative`；现有模式（Survival/Creative/Creator）下等价。
  5. `popResource` 的 `levelData.gameType == Creative` 守卫：Rust Level 无 levelData.game_type；仅在 `isSurvivalType`（!creative）分支调用 → 等价伪造为 false。
  6. `Tile::spawnResources` 里 `level->random`：Rust Level 无 random 字段，经 `random: &mut Random` 注入（同 Node 级卡片惯例）。
  7. `ItemEntity::new_at` 的随机消耗顺序与源构造不同（既有差异，非本卡引入）；仅影响速度/朝向/后续掉落随机序列，不影响 item id/count/aux/throwTime。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `handle_remove_block` 覆盖 level 缺失 / player 未命中 / 方块变化 / 空气 / 创造 / canDestroy 门控
- [x] swing、set_tile(0) 与 UpdateBlock 广播
- [x] `tile_drop` 默认掉落 + 子类覆写（Grass/TallGrass/Leaf/Crop/Stem/Bed/Door/Furnace/LightGem/Melon/Slab/Ore/Cloth/MultiTexture/Quartz/Sapling/Tree）
- [x] shears 分支（TallGrass/LeafTile）
- [x] 掉落参数：count=1 / aux / throw_time=10 / 位置公式
- [x] 客户端 level 无掉落
- [x] 适配器转发（含 is_creative）
- [x] 端到端：登录 + Ready 后 client 发 RemoveBlock(dirt) → 服务端清方块 + 掉落 + 广播 UpdateBlock
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 RemoveBlock 处理 + 方块掉落链 tile_drop |
| 测试 | `golden_tile_drop` **8/8**（新增文件：默认/特殊掉落、aux、Crop/Stem 种子、Leaf 扫描、TallGrass+shears、playerDestroy 回退、client no-op、resource 表）；`mc-net --lib` **221/221**（新增 3：`handle_remove_block_swings_sets_air_broadcasts_and_drops`、`handle_remove_block_can_destroy_gate_blocks_drop`、`server_network_callback_forwards_remove_block`）；`raknet_instance_handlers` **19/19**（新增 `server_remove_block_clears_tile_drops_and_broadcasts_after_login`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | RemoveBlock 需 `isSurvivalType() && player->canDestroy(oldTile)` 双门控：空手打 stone（STONE always_destroyable=false）→ canDestroy=false 无掉落但仍清方块并广播 UpdateBlock；dirt（DIRT always_destroyable=true）→ 掉落 dirt ItemEntity（throw_time=10）。`level->setTile` 的 tileChanged 监听在 Rust 无 LevelListener 机制 → 在 set_tile 成功后显式 `tile_changed` 广播。`Tile::destroy` 基类空，唯一有副作用的 TntTile（data&1 → PrimedTnt）未移植。掉落随机顺序严格按源（count→odds→resource→xo/yo/zo→ItemInstance）。 |
| 后续 | PORT-NET-073：服务端 PlayerAction（RELEASE_USE_ITEM/STOP_SLEEPING）或 Interact 处理（待选） |