---
id: PORT-NET-098
title: "阶段 3 差异收敛（羊 2）：DyePowder 染羊（DyePowderItem::interactEnemy）+ 羊刷怪随机颜色（Sheep::getSheepColor / MobSpawner::finalizeMobSettings）+ 服务端 Interact 接入 interactEnemy"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/kinds.rs
  - crates/mc-world/src/mob_spawner.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-world/tests/golden_kinds.rs
  - crates/mc-world/tests/golden_mob_spawner.rs
  - docs/rewrite/tasks/PORT-NET-098.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-096, PORT-NET-097, PORT-WORLD-039]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-096 登记的差异：「`DyePowderItem::interactEnemy`（染羊）与 `Item::interactEnemy` 其它覆写未移植（基类空）」
与「`Sheep::getSheepColor(random)`（随机颜色生成）仍无调用点/未移植」。

源路径：
- `DyePowderItem::interactEnemy(ItemInstance*, Mob*)`（DyePowderItem.cpp:111-124）；
- `Player::interact(Entity*)`（Player.cpp:696-706）：`item->interactEnemy((Mob*)entity)` 经 `ItemInstance::interactEnemy`（ItemInstance.cpp:161-163）虚分派；
- `Sheep::getSheepColor(Random*)`（Sheep.cpp:148-165）；
- `MobSpawner::finalizeMobSettings(Mob*, Level*, xx, yy, zz)`（MobSpawner.cpp:244-263）：`if (Sheep) setColor(getSheepColor(&level->random)); makeBabyMob(mob, 0.5f);`；
- `ClothTile::getTileDataForItemAuxValue` / `getItemAuxValueForTileData`（ClothTile.h:47-54）：`~aux & 0xf` / `~data & 0xf`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `cloth_tile_data_for_item_aux_value` | aux=1/0 | 14 / 15（`~aux & 0xf`） | L1 |
| 染羊成功 | dye(351, aux=1, count=2) + 未剪毛羊 color=0 | 羊 color→14、count→1；再染同色 → 不变不扣 | L1 |
| 染已剪毛羊 | 羊 sheared=true、dye aux=4 | color 不变、count 不变 | L1 |
| 染非羊 | pig | 无变化（不扣 count） | L1 |
| 非染料物品 | shears(359) + 羊 | 无变化 | L1 |
| `sheep_get_color` | seed 0..96 | `nextInt(100)`：<5→15、<10→7、<15→8、<18→12；否则 `nextInt(500)==0`→6；否则 0 | L1 |
| `finalize_mob_settings` | 羊 + seed | color = `sheep_get_color(random)`；非羊不消费随机 | L1 |
| 刷怪后处理 | `post_process_spawn_mobs` | 生成的羊在 move_to 后 setColor（随机消耗顺序同源） | L1 |
| 服务端 Interact 染羊 | player 选中 dye(351,aux=1,count=2) → sheep | 羊 color 14、count 1；再次同色不扣 | L1 |
| 服务端 Interact 末个染料 | count=1 → 未染色羊 | color 变化、count=0 → 清选中槽（`get_selected()` None） | L1 |
| 服务端 Interact 已剪毛羊 | 羊 sheared | 不染色不消耗 | L1 |

## 3. 源行为笔记

- `DyePowderItem::interactEnemy`（DyePowderItem.cpp:111-124）：`if (mob->getEntityTypeId() == MobTypes::Sheep) { int newColor = ClothTile::getTileDataForItemAuxValue(itemInstance->getAuxValue()); if (!sheep->isSheared() && sheep->getColor() != newColor) { sheep->setColor(newColor); itemInstance->count--; } }`；
- `Sheep::getSheepColor`（Sheep.cpp:148-165）：`nextInt = random->nextInt(100)`；`<5 → 15-DyePowderItem::BLACK(0)=15`；`<10 → 15-GRAY(8)=7`；`<15 → 15-SILVER(7)=8`；`<18 → 15-BROWN(3)=12`；`random->nextInt(500)==0 → 15-PINK(9)=6`；否则 0；
- `MobSpawner::finalizeMobSettings`（MobSpawner.cpp:244-263）：`if (mob->getEntityTypeId() == MobTypes::Sheep) ((Sheep*)mob)->setColor(Sheep::getSheepColor(&level->random)); makeBabyMob(mob, 0.5f);`；
- `MobSpawner::addMob`（:257-262）：`mob->moveTo(...); if (force || canSpawn) { addEntity(mob); finalizeMobSettings(mob, level, ...); }`；
- `ClothTile.h:47-54`：`getTileDataForItemAuxValue(aux) = (~auxValue & 0xf)`；`getItemAuxValueForTileData(data) = (~data & 0xf)`。

## 4. 映射设计

- `crates/mc-world/src/entity/kinds.rs`：
  - `cloth_tile_data_for_item_aux_value` / `cloth_item_aux_value_for_tile_data`（`!aux & 0xf`）；
  - `dye_interact_enemy(item: &mut ItemInstance, mob: &mut Mob)`：显式校验 `item.id == ITEM_DYE_POWDER`（源经 `ItemInstance::interactEnemy` 虚分派到 DyePowderItem）；羊且未剪毛且颜色不同 → `sheep_set_color` + `item.count -= 1`；
  - `sheep_get_color(random) -> i32`（阈值/返回值按源）；
- `crates/mc-world/src/mob_spawner.rs`：
  - 新增 `pub fn finalize_mob_settings(mob: &mut Mob, random: &mut Random)`：仅 SHEEP 设置随机颜色（`makeBabyMob` 未建模，差异）；
  - `post_process_spawn_mobs`：`move_to` 后、`add_mob` 前调用 `finalize_mob_settings(&mut mob, random)`（源 addEntity 无随机，随机消耗顺序一致）；
- `crates/mc-net/src/server_handler.rs`：INTERACT 的 `Target::Mob` 分支在 `sheep_interact`/写回后，对选中物品调用 `dye_interact_enemy(&mut item, &mut level.mobs[mi])` → 写回 carried → `count <= 0` 清选中槽（源 `Player::interact` 末尾）；
- 测试：`golden_kinds` +2（染羊/`sheep_get_color` 逐 seed 对拍）、`golden_mob_spawner` +1（`finalize_mob_settings`）、`mc-net --lib` +1（Interact 染羊/末个染料清槽/已剪毛）。

差异登记：
1. `makeBabyMob(mob, 0.5)`（幼年 50%）未建模（`isBaby` 缺失，既有差异）；
2. `MobSpawner::finalizeMobSettings` 的 `level->random` → Rust `random` 参数（spawner 既有差异）；`post_process_spawn_mobs` 在 `move_to` 后 `add_mob` 前调用 finalize（随机消耗顺序与源一致，`addEntity` 无随机）；
3. `Item::interactEnemy` 仅 `DyePowderItem` 覆写已移植；以 `item.id == ITEM_DYE_POWDER` 显式校验替代虚分派（其余物品基类空）；
4. `ClothTile::getItemAuxValueForTileData` 已补齐但当前无渲染调用（sheep 颜色渲染/`getSheepColor` 渲染层未接）；
5. 客户端 `mc-client` 的 ore/hoe 常量与 golden 数据差异（emerald 388 vs item_table 264 等）未在本卡改动（golden 锁定，待专项）；
6. 服务端 `INTERACT` 对选中物品写回：`ItemInstance` 为 Copy → `set_carried_item(Some(item))`（源为指针原地修改，语义等价）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `dye_interact_enemy` 双条件（未剪毛/颜色不同）与 count--、非羊/非染料/已剪毛无副作用；
- [x] `sheep_get_color` 与源阈值逐 seed 一致；
- [x] `finalize_mob_settings` 仅羊设置颜色且非羊不消费随机；`post_process_spawn_mobs` 调用点；
- [x] 服务端 Interact 染羊/末个染料清槽/已剪毛分支；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛（羊 2）：染羊 + 刷怪随机颜色 + Interact interactEnemy |
| 测试 | `golden_kinds` **37/37**（新增 `dye_interact_enemy_dyes_only_unsheared_sheep`、`sheep_get_color_matches_source_distribution`）；`golden_mob_spawner` **13/13**（新增 `finalize_mob_settings_colors_only_sheep`）；`mc-net --lib` **277/277**（新增 `handle_interact_dyes_sheep_and_consumes_dye`）；`raknet_instance_handlers` 35/35；`golden_tile_drop` 10/10、`golden_heavy_tile` 9/9、`golden_tnt` 8/8、`golden_explosion` 11/11、`golden_level` 29/29、`golden_mob` 22/22；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 染料物品 aux 与羊颜色（cloth data）互为按位取反低 4 位：`newColor = ~aux & 0xf`；(2) 染羊条件 `!isSheared && color != newColor` 才扣染料；(3) `Sheep::getSheepColor` 的颜色值 = `15 - DyePowderItem::COLOR`（BLACK=0→15 白等），阈值 5/5/5/3 与 500 分之一的粉色；(4) 源 `item->interactEnemy` 在 `entity->interact` 返回 false 后执行——剪毛与染色互不阻塞；(5) 染料 count 为 1 时染后清零 → `Player::interact` 清选中槽。 |
| 后续 | PORT-NET-099：继续差异收敛（Tile::use：床/箱子/工作台/门；流体 onPlace；ContainerMenu/GUI；未移植实体 Arrow/Egg/Snowball/Painting；StartGame 平台层；Creeper/BedTile 调用方；服务端 AddItemEntity/AddMob 广播；mc-client ore/hoe 常量与 golden 差异专项）或 ADR-002 阶段 4 |