---
id: PORT-NET-102
title: "阶段 3 差异收敛：Tile::use 子集 3 — 红石矿点亮（RedStoneOreTile::interact/use）+ 容器/工作台类空桩（箱子/工作台/熔炉/切石机）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_use.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-world/tests/golden_tile_use.rs
  - docs/rewrite/tasks/PORT-NET-102.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-101, PORT-WORLD-072]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-101 登记的差异：「其余 `Tile::use` 覆写（BedTile/ChestTile/WorkbenchTile/FurnaceTile/拉杆/按钮/红石等）未移植 → false」。
本卡移植红石矿（`RedStoneOreTile::interact`/`use`，id 73/74）与容器/工作台类（箱子 54、工作台 58、熔炉 61/62、切石机 245）的 `use`，并在服务端 `handle_use_item` 接入。

源路径：
- `RedStoneOreTile::use`（RedStoneOreTile.h:40-45）→ `interact`（:62-67）：粒子 + 未点亮 73 → `setTile(74)`；
- `RedStoneOreTile::attack`/`stepOn`（:30-38）同样调 `interact`（未接线）；
- `ChestTile::use`（ChestTile.cpp:275-307）：TE 检查/顶部实心检查/客户端守卫 → 最终 `player->openContainer(chest); return true;`；
- `WorkbenchTile::use`（WorkbenchTile.h:28-31）：`player->startCrafting(x,y,z,Recipe::SIZE_3X3); return true;`；
- `FurnaceTile::use`（FurnaceTile.cpp:80-88）：客户端 guard；取 furnace TE → `player->openFurnace(furnace); return true;`；
- `StonecutterTile::use`（StonecutterTile.h:26-29）：`player->startStonecutting(x,y,z); return true;`；
- 源 `Player::openContainer`（Player.cpp:802-804）、`startCrafting`（:640-641）、`openFurnace`（:646-647）、`startStonecutting`（:643-644）实现均为**空桩**（无任何可观测副作用）；
- `Tile::redStoneOre` 73 / `redStoneOre_lit` 74（Tile.cpp）；`Tile::chest` 54（Tile.cpp:205）、`workBench` 58（:209）、`furnace` 61/`furnace_lit` 62（:212-213）、`stonecutterBench` 245（:261）；
- `ServerSideNetworkHandler::handle(UseItemPacket*)`（:500-532）：`if (t && t->use(level, x, y, z, player)) return;`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 红石矿 interact | tile 73 data=0 | 返回 true；tile→74（lit）；再调用返回 false（已 lit 不改） | L1 |
| 红石矿 use | tile 73 | `interact` 点亮后返回 false（不吞物品使用） | L1 |
| 容器 use 判定 | 54/58/61/62/245 | `container_use_tile` = true；54+1 等 → false | L1 |
| 服务端使用红石矿 | UseItemPacket(4,64,4, face=1) + 手上石头 1 | tile (4,64,4)→74；`UpdateBlock(4,4,64,74,0)`；use=false → 继续 useItemOn，石头放置于 (4,65,4)=1 | L1 |
| 服务端使用容器类 | 箱子/工作台/熔炉/熔炉lit/切石机 + 手上石头 | use=true → 不放置（(x,65,4)=0）、物品 count 不变、sink.all/except 为空 | L1 |
| 空手使用红石矿 | item=null | 点亮 + UpdateBlock；随后 item null 提前 return | L1 |

## 3. 源行为笔记

- `RedStoneOreTile::use`（RedStoneOreTile.h:40-45）：`interact(level,x,y,z); return Tile::use(level,x,y,z,player);`（基类 false，故不吞物品使用）；
- `interact`（:62-67）：`poofParticles(level,x,y,z); if (id == redStoneOre->id) level->setTile(x,y,z, redStoneOre_lit->id);`；
- `poofParticles`（:69-91）：`level->addParticle(reddust, ...)` 6 次（客户端粒子）；
- `ChestTile::use`：`te=getTileEntity; if(!isType(te,Chest)) return true; if(isSolidBlockingTile(x,y+1,z)) return true; if(!client) player->openContainer(chest); return true;`（PC 版 openContainer 为空桩 → 无可观测效果）；
- `FurnaceTile::use`：`if(isClientSide) return true; furnace=getTileEntity; if(furnace) player->openFurnace(furnace); return true;`（openFurnace 空桩）；
- `WorkbenchTile::use`/`StonecutterTile::use`：`player->startCrafting/startStonecutting; return true;`（空桩）。

## 4. 映射设计

- `crates/mc-world/src/tile_use.rs` 扩展：
  - 常量 `REDSTONE_ORE_ID=73`、`REDSTONE_ORE_LIT_ID=74`、`CHEST_ID=54`、`WORKBENCH_ID=58`、`FURNACE_ID=61`、`FURNACE_LIT_ID=62`、`STONECUTTER_ID=245`；
  - `redstone_ore_interact(level,x,y,z) -> bool`：id==73 → `level.set_tile(x,y,z,74)`（返回 set_tile 结果）；已 74 → false；粒子 no-op（差异）；
  - `redstone_ore_use(level,x,y,z) -> bool`：interact 后返回 false；
  - `container_use_tile(level,x,y,z) -> bool`：id ∈ {54,58,61,62,245}；
- `crates/mc-net/src/server_handler.rs`：`handle_use_item` 在门/活板门分支之后、`packet.item.is_null()` 之前：
  - `container_use_tile` → `return`（源 use=true 吞掉物品使用；无包、无 GUI）；
  - 红石矿 73/74 → `redstone_ore_interact`；变化则 `tile_changed`（UpdateBlock）；**不 return**（源 use=false，继续 useItemOn/放置）；
- 测试：`golden_tile_use` 新增 2 项（红石矿 interact/use、容器 id 集合）；`mc-net --lib` 新增 `server_use_item_on_redstone_ore_lights_and_containers_consume_use`。

差异登记：
1. `poofParticles`（红石粒子）依赖客户端 `addParticle`，Rust `Level` 无粒子队列 → no-op（粒子表现差异）；
2. `RedStoneOreTile::tick`（lit→unlit，`getTickDelay=30`，`setTicking(true)` 由源 `Level::tickTiles` 驱动）未移植 → 点亮态不自动复原；
3. `RedStoneOreTile::attack`/`stepOn` 调 `interact` 未接线（方块攻击/踩踏路径未移植或未接）；
4. 容器/TileEntity/GUI 系统未移植；源 `openContainer`/`openFurnace`/`startCrafting`/`startStonecutting` 实现为空桩（Player.cpp:640-647,802-804）→ 这些 `use` 的可观测行为仅为「返回 true」（吞掉物品使用）；ChestTile 的 TE/顶部实心检查、FurnaceTile 的 furnace TE 检查不改变返回值；
5. `getTileEntity` 未移植 → Chest/Furnace use 的 TE 分支观察不到（源空桩已无效果，等价）；
6. `NetherReactor::use`（id 247）未移植（区块/世界改造依赖）；`StonecutterTile` 仅 id 集合，startStonecutting 空桩；
7. Handler 顺序：`Tile::use` 在 `packet.item.isNull()` 之前（红石矿空手也点亮；容器空手也吞 use）；
8. 红石矿点亮后 `set_tile` 触发 `on_tile_place/update_neighbors_at`（Rust 093 接线），源 `setTile` 同样更新邻居——行为一致（无额外差异）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 红石矿 interact/use 行为（73→74、use=false）；
- [x] 容器类 id 集合与 use=true 语义；
- [x] 服务端：红石矿点亮 UpdateBlock + 继续物品使用；容器类吞物品使用、无包；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：Tile::use 子集 3（红石矿 + 容器/工作台空桩） |
| 测试 | `golden_tile_use` **6/6**（新增 2 项）；`golden_door` 5/5、`golden_level` 29/29、`golden_mob` 22/22、`golden_kinds` 37/37、`golden_item_entity` 16/16、`golden_tile_drop` 10/10、`golden_tnt` 8/8、`golden_explosion` 11/11、`golden_heavy_tile` 9/9、`golden_mob_spawner` 13/13；`mc-net --lib` **282/282**（新增红石矿/容器测试）；`raknet_instance_handlers` 35/35；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 红石矿 `use` 调用 `interact` 后返回基类 false → 服务端必须**继续**物品使用（点亮与放置同时发生）；(2) 源 `ChestTile::use`/`FurnaceTile::use`/`WorkbenchTile::use`/`StonecutterTile::use` 在本平台全部依赖空桩（openContainer/openFurnace/startCrafting/startStonecutting），可观测行为仅为「吞掉物品使用」；(3) `poofParticles` 是客户端粒子 API，世界层无队列 → 只能登记差异；(4) lit 红石矿复原依赖 `Level::tickTiles`（未移植），点亮态会常驻；(5) handler 中 `Tile::use` 必须在 `packet.item.isNull()` 之前执行——空手也能点亮/吞用。 |
| 后续 | PORT-NET-103：继续差异收敛（BedTile::use + 睡眠系统；流体 onPlace；ContainerMenu/GUI；未移植实体 Arrow/Snowball/Egg/Painting；StartGame 平台层；Creeper/BedTile 调用方；服务端 AddMob/刷怪接线；mc-client ore/hoe 常量与 golden 差异专项）或 ADR-002 阶段 4 |