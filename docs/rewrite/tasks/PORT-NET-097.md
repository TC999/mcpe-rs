---
id: PORT-NET-097
title: "差异修正：tile_drop 物品 id 漏 +256（与 item_table / 源 Item::items 对齐）+ 常量一致性测试"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_drop.rs
  - crates/mc-world/src/entity/kinds.rs
  - crates/mc-world/tests/golden_tile_drop.rs
  - docs/rewrite/tasks/PORT-NET-097.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-072, PORT-NET-094, PORT-NET-096]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

修正 PORT-NET-096 发现并登记的差异：「`tile_drop::ITEM_SHEARS=103` 与 item id 359 不一致（疑似漏 +256）」。
排查后确认 `tile_drop.rs` 的全部 `ITEM_*` 物品常量都误用了源 `Item.cpp` 的构造参数（raw id），
而源 `Item` 构造会把 id 加 256（`Item::items[id]` 下标即物品 id）；`item_table::item(id)`、背包/网络/`ItemInstance` 均使用 +256 后的 id。
这导致方块掉落物 id 与物品表/背包/网络不一致（如煤掉 7 而非 263），并使 `player_destroy` 的 shears 分支永远匹配不到真实剪刀(359)。

源路径：
- `Item.cpp:171-277`：`new AppleItem(4)` / `new CoalItem(7)` / `new EmeraldItem(8)` / `new SeedsItem(39)` / `new WheatItem(40)` / `new DoorItem(68/74)` /
  `new DyePowderItem(95)` / `new BedItem(99)` / `new ShearsItem(103)` / `new MelonItem(104)` / `new SeedsItem(106)` / `new Item(62)`（flint）——构造参数为 raw id；
- 源 `Item::items` 数组下标 = 参数 + 256（与 `item_table.rs` 的 `ItemDef.id`：260/263/264/295/296/324/330/348/351/355/359/360/362/318 一致）；
- `Tile::spawnResources` / `playerDestroy` / `getResource`（Tile.cpp:455-471 / 642-646）使用这些物品 id 生成 `ItemEntity`；
- `Sheep::interact`（Sheep.cpp:87-103）使用 `Item::shears->id`（359）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 常量对齐 | `ITEM_*` 全部常量 | 与 `item_table::item(id).desc_id` 对应：apple=260、coal=263、emerald=264、seedsWheat=295、wheat=296、doorWood=324、doorIron=330、yellowDust=348、dyePowder=351、bed=355、shears=359、melon=360、seedsMelon=362、flint=318 | L1 |
| 掉落物 id | `spawn_resources(TILE_COAL_ORE/...)` | 生成 `ItemEntity.item.id == 263`（不再是 7）等 | L1 |
| 剪刀破坏 | `player_destroy(..., selected_item_id=Some(ITEM_SHEARS))` | shears=359 命中 shears 分支（高草/树叶掉方块本身） | L1 |
| Sheep 共享常量 | `kinds::SHEARS_ITEM_ID` | == `tile_drop::ITEM_SHEARS` (359) | L1 |

## 3. 源行为笔记

- 源 `Item::Item(int id)`：物品 id = 构造参数 + 256（`Item::items[id] = this`；`Tile::getResource` 返回 tile id（0..255 的 tile item）或物品 id（256+））；
- `tile_drop.rs` 的 tile id 常量（`TILE_*`）不需要 +256（tile item id 与 tile id 相同，源 `Tile::getResource` 默认返回 `id`）；只有 `ITEM_*` 需 +256；
- `ITEM_FLINT=318`（本轮 PORT-NET-094 加入）已按物品 id 写对（raw 62 + 256）。

## 4. 映射设计

- `crates/mc-world/src/tile_drop.rs`：13 个 `ITEM_*` 常量改为 +256 后的物品 id，并补注释说明「源 Item 构造 id = 参数+256」；`ITEM_FLINT` 保持 318；
- `crates/mc-world/src/entity/kinds.rs`：`SHEARS_ITEM_ID` 改为 `crate::tile_drop::ITEM_SHEARS`（单一来源）；
- `crates/mc-world/tests/golden_tile_drop.rs`：新增 `item_id_constants_match_item_table`（逐项核对 `item_table::item(id)` 的 desc_id），并断言 shears=359 与 `kinds::SHEARS_ITEM_ID` 一致；既有测试使用常量，语义不变。

差异登记：
1. `mc-client` 侧 `ore_resource.rs::ITEM_EMERALD=388`、`hoe_item.rs::ITEM_SEEDS_WHEAT=315` 与 `item_table`（264 / 295）不一致（客户端既有常量，未在本卡范围；登记后续修正）；
2. 本卡只改 `tile_drop` 物品 id 常量；`Tile::getResource` 返回的 tile id（如 cloth 35、dirt 3）与源一致不需要 +256；
3. 旧测试/代码若使用硬编码 raw item id（如 7/103）会与常量不一致——全量测试已通过（测试普遍使用常量；`item_id_constants_match_item_table` 锁定）；
4. `Sheep::interact`、`player_destroy` shears 分支现在都使用 359（本卡前 103 实际无法命中真实剪刀）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `tile_drop` 的 13 个 `ITEM_*` 常量与 `item_table` 对应项一致；
- [x] 掉落/`player_destroy` shears 分支使用正确物品 id；
- [x] `Sheep::interact` 与 `tile_drop` 共享 `ITEM_SHEARS`；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异修正：`tile_drop` 物品 id 偏移（+256）与常量一致性 |
| 测试 | `golden_tile_drop` **10/10**（新增 `item_id_constants_match_item_table`）；`golden_kinds` 35/35（Sheep 剪毛测试继续通过，shears=359）；`golden_mob` 22/22、`golden_heavy_tile` 9/9、`golden_tnt` 8/8、`golden_explosion` 11/11、`golden_level` 29/29、`golden_item_entity` 16/16；`mc-net --lib` 276/276、`raknet_instance_handlers` 35/35；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源 `Item::Item(int id)` 把物品 id 设为 参数+256，`Item.cpp:171-277` 的构造参数是 raw id；`tile_drop` 之前直接抄了 raw id，导致掉落物与 `item_table`/背包/网络不一致；(2) tile id（<256）作为 tile-item id 无需 +256（cloth 35、dirt 3 等保持原样）；(3) `ITEM_FLINT=318` 在 PORT-NET-094 已按物品 id 写对；(4) `player_destroy` 的 shears 判定（`Some(ITEM_SHEARS)`）此前因 103≠359 永远不命中——修正后高草/树叶剪刀掉落真正生效；(5) mc-client 两个独立常量（388/315）仍偏，登记后续。 |
| 后续 | PORT-NET-098：继续差异收敛（Tile::use：床/箱子/工作台/门；流体 onPlace；ContainerMenu/GUI；未移植实体 Arrow/Egg/Snowball/Painting；StartGame 平台层；Creeper/BedTile 调用方；DyePowder 染羊；服务端 AddItemEntity/AddMob 广播；mc-client ore/hoe 物品常量）或 ADR-002 阶段 4 |