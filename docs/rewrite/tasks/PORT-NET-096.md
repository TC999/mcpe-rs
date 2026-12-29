---
id: PORT-NET-096
title: "阶段 3 差异收敛：Sheep::interact（剪毛掉落）+ Sheep NBT（Sheared/Color）+ 服务端 Interact 接线（Player::interact 子集）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/kinds.rs
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-world/tests/golden_kinds.rs
  - docs/rewrite/tasks/PORT-NET-096.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-094, PORT-NET-079, PORT-WORLD-039]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-094 登记的差异：「`Sheep::interact`（剪刀剪毛掉落，Sheep.cpp:91-100）未移植」「Sheep NBT `Sheared`/`Color` 未接入」
与 PORT-NET-079 登记：「服务端 `Interact` 的 `player->interact(entity)`（`entity->interact` / `item->interactEnemy`）未移植 → 等价 no-op」。

源路径：
- `Sheep::interact(Player*)`（Sheep.cpp:87-103）；
- `Player::interact(Entity*)`（Player.cpp:696-706）；`GameMode::interact`（GameMode.cpp:34-36）→ `player->interact(entity)`；
- `Entity::interact` 基类 false（Entity.cpp:940-944 附近）；Pig/PigZombie 显式 false，Cow 委托基类；
- `Sheep::addAdditionalSaveData` / `readAdditionalSaveData`（Sheep.cpp:108-120）；
- `ServerSideNetworkHandler::handle(InteractPacket*)`（:452-471）Interact 分支：`player->swing(); minecraft->gameMode->interact(player, entity);`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| Sheep 剪毛 | 手持 shears(359)、未剪毛、非客户端 | `setSheared(true)`；`count = 1+nextInt(3)` 个 cloth(35,1,aux=color) 于 `(x,y+1,z)`；每个 `throw_time=10` 且 `yd += nextFloat()*0.05`、`xd/zd += (nextFloat()-nextFloat())*0.1`；返回 false | L1 |
| Sheep 剪毛（客户端） | `is_client_side=true` | 不设置剪毛/不生成掉落；仍 `item.hurt(1)` | L1 |
| 剪刀消耗 | 非剪毛/剪毛后 | `item.hurt(1)` 仅在命中条件时；剪毛后再交互无副作用、不再消耗 | L1 |
| 非剪刀物品 | 手持 dirt(3) | 不剪毛、无掉落、返回 false | L1 |
| Sheep NBT 写 | color=5、sheared=true | `Sheared=Byte(1)`、`Color=Byte(5)`（Tag 无 Boolean → Byte） | L1 |
| Sheep NBT 读 | 上述 tag | color=5、sheared=true | L1 |
| 非羊 NBT | Pig | 不写 `Sheared`/`Color` | L1 |
| 服务端 Interact 羊 | player 手持剪刀、source/target 有效 | swing；羊剪毛 + cloth 掉落；剪刀 aux+1；`send_except(Interact)`；`sink.all` 空 | L1 |
| 服务端 Interact Pig | target=pig | swing；无副作用（Pig::interact false）；`send_except(Interact)` | L1 |
| 服务端 Interact Player/ItemEntity | target=player/item | `Entity::interact` 基类 false → 仅 swing + 转发 | L1 |
| level 缺失 | — | no-op | L1 |

## 3. 源行为笔记

- `Sheep::interact`（Sheep.cpp:87-103）：`item = player->inventory->getSelected(); if (item && item->id == Item::shears->id && !isSheared() && !isBaby()) { if (!level->isClientSide) { setSheared(true); count = 1 + random.nextInt(3); for count { ie = spawnAtLocation(new ItemInstance(Tile::cloth->id, 1, getColor()), 1); ie->yd += random.nextFloat()*0.05; ie->xd += (random.nextFloat()-random.nextFloat())*0.1; ie->zd += (random.nextFloat()-random.nextFloat())*0.1; } } item->hurt(1); } return super::interact(player);`；
- `Player::interact`（Player.cpp:696-706）：`if (entity->interact(this)) return; ItemInstance* item = inventory->getSelected(); if (item != NULL && entity->isMob()) { item->interactEnemy((Mob*)entity); if (item->count <= 0) inventory->clearSlot(inventory->selected); }`；
- `Item::interactEnemy` 基类空（Item.h:311）；仅 `DyePowderItem::interactEnemy` 覆写（DyePowderItem.cpp:111，染羊）；
- `Sheep::addAdditionalSaveData`（:108-113）：`putBoolean("Sheared", isSheared()); putByte("Color", (char)getColor());`；`readAdditionalSaveData`（:115-120）对应读取。

## 4. 映射设计

- `crates/mc-world/src/entity/kinds.rs`：
  - 新增 `SHEARS_ITEM_ID=359`（源 `new ShearsItem(103)` → id 103+256，与 item_table `Shears` 一致）；
  - 新增 `pub fn sheep_interact(level: &mut Level, mob: &mut Mob, player_idx: usize) -> bool`：读 `level.entities[player_idx].inventory.get_selected()`；条件命中时非客户端 `sheep_set_sheared(true)` + `1+nextInt(3)` 个 `level.spawn_item(x, y+1, z, 35, 1, color, rng)`（`throw_time=10` + 速度扰动，`rng` = 借出的 `mob.random`）→ `item.hurt(1)` 写回 carried → 返回 false（`super::interact` 基类 false）；
- `crates/mc-world/src/entity/mob.rs`：`add_additional_save_data` / `read_additional_save_data` 对 `entity_type == SHEEP` 特判写/读 `Sheared`/`Color`（Tag 无 Boolean → `Tag::Byte(0/1)`）；
- `crates/mc-net/src/server_handler.rs`：`handle_interact` 的 INTERACT 分支：swing + `Target::Mob` 时若 `SHEEP` 调 `kinds::sheep_interact(level, &mut mob, src_idx)` 并写回；随后按源 `item->interactEnemy`（基类空）检查 `item.count <= 0` 清选中槽；`Target::Player/Item` 无动作；仍 `send_except(Interact)`；
- `Target` 枚举加 `#[derive(Clone, Copy)]`（attack/interact 两个分支复用）；
- 测试：`golden_kinds` 新增 3 项（剪毛掉落/非剪刀/Sheep NBT），`mc-net --lib` 新增 1 项（Interact 羊/Pig/Player 分支）。

差异登记：
1. `isBaby()` 未建模 → 视为非 baby（源 `!isBaby()` 守卫）；`Mob::die` 的 `if (!isBaby()) dropDeathLoot` 同样按非 baby（既有模型差异）；
2. `DyePowderItem::interactEnemy`（染羊）与 `Item::interactEnemy` 其它覆写未移植（基类空）→ 仅计数清槽；
3. `Sheep` NBT 的 `Sheared` 源为 Boolean，Rust `Tag` 无 Boolean → 以 Byte 0/1 表达（差异登记）；子类 NBT 以 `entity_type` 特判（Rust 无虚覆盖）；
4. 剪毛掉落由 `Level::spawn_item` 直接加入（源 `spawnAtLocation` → `level->addEntity`）；`AddItemEntity` 的 `entityAdded` 广播仍为既有差异；
5. `Sheep::getSheepColor(random)`（随机颜色生成）仍无调用点/未移植（spawn 默认 0）；
6. `tile_drop::ITEM_SHEARS=103` 与 item id 359 不一致（疑似漏 +256，未在本卡改动；`player_destroy` 的 shears 分支仍用 103，登记待专项卡）；
7. `sheep_interact` 返回 false（源 `super::interact` 基类 false），因此 `Player::interact` 会继续执行 `item->interactEnemy`（基类空）——本卡按此顺序建模。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Sheep::interact` 的 shears 条件、剪毛标记、cloth×count（aux=颜色/速度扰动/throwTime=10）、`item.hurt(1)`、返回值；
- [x] 非剪刀/已剪毛/客户端分支；
- [x] Sheep NBT `Sheared`/`Color` 写读，非羊不写；
- [x] 服务端 Interact 分支：羊剪毛 + 转发；Pig/Player/Item 无副作用；level 缺失 no-op；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：Sheep 剪毛 interact + Sheep NBT + 服务端 Interact（Player::interact 子集） |
| 测试 | `golden_kinds` **35/35**（新增 `sheep_interact_shears_and_drops_cloth`、`sheep_interact_requires_shears`、`sheep_nbt_roundtrip_sheared_and_color`）；`mc-net --lib` **276/276**（新增 `handle_interact_shears_sheep_with_shears_and_forwards`）；`raknet_instance_handlers` 35/35；`golden_heavy_tile` 9/9、`golden_tnt` 8/8、`golden_explosion` 11/11、`golden_level` 29/29、`golden_mob` 22/22、`golden_tile_drop` 9/9；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) `Sheep::interact` 命中条件时 **返回值仍为 false**（`super::interact` 基类 false），故 `Player::interact` 会继续执行 `item->interactEnemy`（基类空）——剪毛不能靠返回值短路；(2) 剪毛的射弹/掉落速度扰动使用 `Mob::random`（count + 每物品 5 次 nextFloat）；(3) 源 `spawnAtLocation(..., yOffs=1)` → 掉落 y = y+1 且 `throwTime=10`；(4) `Tag` 无 Boolean，Sheared 以 Byte 0/1 表达；(5) 服务端 Interact 的 `Target` 需在 attack/interact 两分支复用 → 加 Copy；(6) `tile_drop::ITEM_SHEARS`(103) 与 item id 359 不一致（已知差异）。 |
| 后续 | PORT-NET-097：继续差异收敛（Tile::use：床/箱子/工作台/门；流体 onPlace；ContainerMenu/GUI；未移植实体 Arrow/Egg/Snowball/Painting；StartGame 平台层；Creeper/BedTile 调用方；DyePowder 染羊；服务端 AddItemEntity/AddMob 广播；tile_drop item id 偏移专项）或 ADR-002 阶段 4 |