---
id: PORT-NET-086
title: "阶段 3 差异收敛：ChestTile/FurnaceTile 的 onRemove 容器掉落 + onPlace recalcLockDir（含 Level.random）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
  - docs/rewrite/tasks/PORT-NET-086.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-085, PORT-WORLD-030]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-085 登记的差异：「其它 Tile 子类的 onPlace/onRemove（ChestTile::onRemove 掉落箱内物 / FurnaceTile 等）未移植」。

源路径：
- `ChestTile::onPlace`（ChestTile.cpp:32-36）→ `super::onPlace`（EntityTile）+ `recalcLockDir`（:79-132）；
- `ChestTile::onRemove`（:241-276）→ 服务端逐槽散落箱内物品 → `super::onRemove`（EntityTile → `removeTileEntity`）；
- `FurnaceTile::onPlace`（FurnaceTile.cpp:27-31）→ `super::onPlace` + `recalcLockDir`（:157-175）；
- `FurnaceTile::onRemove`（:126-155）→ 服务端逐槽散落 3 格物品（`!noDrop`）→ `super::onRemove`；
- `Level.h:309 Random random`（方块/实体随机行为用）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| chest 移除掉落 | chest(54) 内槽0=264×5、槽1=265×70(aux1) | `set_tile(1,64,2,0)` → 掉落物 id/count 总和分别 5 与 70（分堆：每次 `nextInt(21)+10`）；位置在 `(x+0.1..x+0.9, y+0.1..y+0.9, z+0.1..z+0.9)`；TE 移除 | L1 |
| furnace 移除掉落 | furnace(61) 槽0=263×3、槽1=null、槽2=4×12 | `set_tile(3,64,2,0)` → 掉落物 263 总 3、4 总 12；TE 移除 | L1 |
| 客户端移除 | `is_client_side=true` 的 chest 移除 | 不产生任何掉落物（源 `!level->isClientSide` 守卫） | L1 |
| 空容器移除 | 空 chest | 不产生掉落物 | L1 |
| chest recalcLockDir | `set_tile_and_data(1,64,2,54,2)`、北侧 (1,64,1)=stone | data 由 2(NORTH) 调整为 3(SOUTH)；chest TE 仍创建 | L1 |
| chest recalcLockDir：set_tile 路径 | `set_tile(3,64,2,54)` | data 保持 0（set_tile 恒清 data，0 不进入调整分支） | L1 |
| chest recalcLockDir：无阻挡 | `set_tile_and_data(5,64,2,54,2)`、四周空 | data 保持 2 | L1 |
| furnace recalcLockDir：东侧实心 | `set_tile_and_data(7,64,2,61,0)`、(8,64,2)=stone | data = 4(WEST) | L1 |
| furnace recalcLockDir：西侧实心 | `set_tile_and_data(12,64,2,62,0)`、(11,64,2)=stone | data = 5(EAST) | L1 |
| furnace recalcLockDir：四周空 | `set_tile_and_data(15,64,2,61,0)` | data = 3(SOUTH) | L1 |
| 客户端 recalcLockDir | `is_client_side=true`、`set_tile_and_data(9,64,2,54,2)` | data 保持 2（源 `isClientSide` 早退） | L1 |

## 3. 源行为笔记

- `ChestTile::onRemove`（ChestTile.cpp:241-276）：`if (!level->isClientSide)` → `te = level->getTileEntity(x,y,z)`；`te->type == Chest` 时对 `0..getContainerSize()` 每个非空 `item`：`xo/yo/zo = random.nextFloat()*0.8+0.1`（每件物品三次）→ `while (item->count > 0)`：`count = random.nextInt(21)+10`（超过剩余取剩余）→ `ItemEntity(level, x+xo, y+yo, z+zo, ItemInstance(id, count, aux))` → `pow = 0.05`；`xd = random.nextGaussian()*pow`、`yd = random.nextGaussian()*pow + 0.2`、`zd = random.nextGaussian()*pow` → `level->addEntity`；最后 `super::onRemove`。
- `FurnaceTile::onRemove`（FurnaceTile.cpp:126-155）：同上但 `if (!noDrop && !level->isClientSide)`，物品来源为 3 格 `container->getItem(i)`。
- `ChestTile::recalcLockDir`（:79-132）：`if (level->isClientSide) return;`；`n/s/w/e = getTile(...)`；双箱分支在源中**已注释**，实际走 `lockDir = level->getData(x,y,z)`；若 `(lockDir==NORTH && solid[n]) || (SOUTH && solid[s]) || (WEST && solid[w]) || (EAST && solid[e])`，则按四个**独立 if** 调整（`solid[n]&&!solid[s] → SOUTH` 等）；最后 `level->setData(x,y,z,lockDir)`。
- `FurnaceTile::recalcLockDir`（:157-175）：`if (isClientSide) return;`；`lockDir = 3`；`solid[e]&&!solid[w] → 4`；`else if solid[w]&&!solid[e] → 5`；`else if solid[s]&&!solid[n] → 2`；`else if solid[n]&&!solid[s] → 3`；`setData`。
- `Facing`（Facing.h:9-14）：DOWN=0 / UP=1 / NORTH=2 / SOUTH=3 / WEST=4 / EAST=5。
- `Tile::solid` 由 `Tile::init()` 的 `solid[id] = isSolidRender()` 派生（Tile.cpp:384），Rust 侧已有 `tile_table::is_solid`。
- `Level.h:309 Random random`：源默认构造以 `getTimeMs()` 播种。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：
  - 结构体新增 `pub random: Random`（`Level::new` 用 `Random::new(0)`；差异：源 `getTimeMs()` 播种，headless 需可复现）。
  - `set_tile` / `set_tile_and_data`：改为 `on_tile_remove(x,y,z,old)` / `on_tile_place(x,y,z,new)` 分派（客户端 `set_tile_and_data` 仍只做 `old != new && isEntityTile[old] → remove_tile_entity`）。
  - `on_tile_remove`：54/61/62 → `drop_tile_entity_contents` + `remove_tile_entity`；63/68/247 → `remove_tile_entity`；其它 → 空（`Tile::onRemove` 基类空）。
  - `drop_tile_entity_contents`：`is_client_side` 早退；chest 取 `container.get_item(0..container_size())` 非空项、furnace 取 `items[3]`；每件 `xo/yo/zo = next_float()*0.8+0.1` → `while remaining > 0` 分堆 `next_int_bounded(21)+10` → `spawn_item(x+xo, y+yo, z+zo, id, count, aux)` → `xd/yd/zd = next_gaussian()*0.05`（`yd += 0.2`）。
  - `on_tile_place`：54 → `on_entity_tile_place` + `chest_recalc_lock_dir`；61/62 → `on_entity_tile_place` + `furnace_recalc_lock_dir`；63/68/247 → `on_entity_tile_place`；其它 → 空。
  - `on_entity_tile_place`：`new_tile_entity_for_tile` → `set_tile_entity`。
  - `chest_recalc_lock_dir` / `furnace_recalc_lock_dir`：按源逐行（含 `is_client_side` 早退、`tile_table::is_solid` 取 `Tile::solid`、末尾 `set_data`）。
- 差异（登记）：
  1. `FurnaceTile::noDrop` 静态标志（点燃/熄灭切换方块时抑制掉落）未建模 → 等价 `noDrop = false`；
  2. `HeavyTile::onPlace`（重力下落）、`StoneSlabTile::onPlace`（双半砖合并）、`LiquidTileDynamic::onPlace`（流体扩散）未移植；
  3. `ItemEntity` 构造经 `ItemEntity::new_at`（随机消耗顺序与源 ctor 不同，既有差异 PORT-NET-079）；掉落速度随后覆盖；
  4. `Level.random` 以 0 播种（源 `getTimeMs()`）；调用方可 `set_seed`；
  5. `ChestTile::onPlace` 的双箱 `recalcLockDir` 调用在源中已注释，未移植（同源）；
  6. `set_tile` 的 `old` 取值在写入**之前**（源 `LevelChunk::setTile` 读 `blocks` 后再写），`get_tile_entity_mut` 仍能取到即将移除的 TE（源同序）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] chest/furnace 移除时容器内容按源分堆规则散落（id/count 守恒、位置在方块内随机偏移、速度 `nextGaussian*0.05` + yd 0.2）
- [x] 客户端移除不落物；空容器不落物
- [x] chest recalcLockDir（阻挡调整、set_tile 路径 data=0 不调整、无阻挡保持）
- [x] furnace recalcLockDir（东/西侧实心、四周空默认 SOUTH）
- [x] 客户端不重算 lockDir
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：ChestTile/FurnaceTile onRemove 容器掉落 + onPlace recalcLockDir（含 Level.random） |
| 测试 | `golden_level` **29/29**（新增 `level_tile_hooks_drop_container_contents_on_remove`、`level_tile_hooks_recalc_lock_dir_for_chest_and_furnace`）；`mc-net --lib` **262/262**；`raknet_instance_handlers` **32/32**；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源 `ChestTile::onRemove` 与 `FurnaceTile::onRemove` 的散落规则完全一致（`xo/yo/zo` 每件三次、`nextInt(21)+10` 分堆、`nextGaussian*0.05` 速度、`yd+0.2`）；(2) 两处 `recalcLockDir` 语义不同：Chest 以现有 `getData` 为基准仅在被对应实心邻居阻挡时用**四个独立 if** 调整，Furnace 恒以 SOUTH 为默认按 `else if` 链择向；(3) 两者都有 `isClientSide` 早退；(4) Chest 的双箱 `recalcLockDir` 在源中已注释，故只用 `getData` 分支；(5) `FurnaceTile::noDrop` 为静态标志，仅在 lit 切换自身方块时置位，本卡按 `false` 处理。 |
| 后续 | PORT-NET-087：继续差异收敛（Explosion、ContainerMenu/GUI、Painting/FallingTile/Arrow/TNT/Egg/Snowball、StartGame 平台层、HeavyTile/StoneSlab/流体 onPlace）或 ADR-002 阶段 4 |