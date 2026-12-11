---
id: PORT-WORLD-025
title: 物品核心：Item 基类语义 + Tier + 注册表 initItems（mc-world 层，L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/item/**
  - crates/mc-world/tests/golden_item.rs
  - cpp/tools/golden/golden_gen.cpp
  - cpp/tools/golden/CMakeLists.txt
  - tests/golden/item/**
source_files:
  - cpp/handheld/src/world/item/Item.h
  - cpp/handheld/src/world/item/Item.cpp
  - cpp/handheld/src/world/item/ItemCategory.h
  - cpp/handheld/src/world/item/UseAnim.h
  - cpp/handheld/src/world/item/DiggerItem.h
  - cpp/handheld/src/world/item/WeaponItem.h
  - cpp/handheld/src/world/item/PickaxeItem.cpp
  - cpp/handheld/src/world/item/ShovelItem.cpp
  - cpp/handheld/src/world/item/HatchetItem.cpp
  - cpp/handheld/src/world/item/HoeItem.h
  - cpp/handheld/src/world/item/HoeItem.cpp
  - cpp/handheld/src/world/item/FoodItem.h
  - cpp/handheld/src/world/item/BowlFoodItem.h
  - cpp/handheld/src/world/item/ArmorItem.h
  - cpp/handheld/src/world/item/ArmorItem.cpp
  - cpp/handheld/src/world/item/ShearsItem.h
  - cpp/handheld/src/world/item/CoalItem.h
  - cpp/handheld/src/world/item/SeedItem.h
  - cpp/handheld/src/world/item/TilePlanterItem.h
  - cpp/handheld/src/world/item/TileItem.h
  - cpp/handheld/src/world/item/AuxDataTileItem.h
  - cpp/handheld/src/world/item/ClothTileItem.h
  - cpp/handheld/src/world/item/LeafTileItem.h
  - cpp/handheld/src/world/item/SaplingTileItem.h
  - cpp/handheld/src/world/item/StoneSlabTileItem.h
  - cpp/handheld/src/world/level/tile/Tile.cpp
depends_on: [PORT-WORLD-007]
equivalence: L1
estimate: 2d
---

## 1. 目标

建立 mc-world 层的物品定义核心：`Item` 基类默认值、`Tier` 材质表、`ItemCategory` 类别、
`Item::initItems()` 全部 95 个普通物品注册（Item.cpp:168-288）、`Tile::init()` 尾部的
8 个特殊 TileItem（Tile.cpp:279-287）与「tile id<256 默认补 TileItem」循环（Tile.cpp:289-299），
以及 Digger/Weapon/Shears 家族的纯函数行为（挖掘速度/攻击伤害/特殊破坏/耐久消耗）。

本卡只移植「不依赖 Level/Player/Mob 指针」的纯数据与纯函数；`useOn/use` 等交互方法在
PORT-WORLD-026（ItemInstance）与后续交互卡中经 trait 钩子落地。

## 2. 行为规格（Spec）

### 2.1 基类默认值（源 Item.h:212-226、Item.h:393-405）

| 项 | 值 | 源 |
|---|---|---|
| id 偏移 | 实际 id = 256 + 构造参数 | Item.h:213 |
| maxStackSize 默认 | 64 | Item.h:20/215 |
| maxDamage 默认 | 32 | Item.h:216 |
| category 默认 | -1 | Item.h:217 |
| handEquipped/stackedByData/craftingRemaining 默认 | false/false/NULL | Item.h:218-219/214 |
| setIcon(column,row) | icon = column + row*16（ICON_COLUMNS=16） | Item.h:24/248-251 |
| canBeDepleted | maxDamage>0 且非 stackedByData | Item.h:240-242 |
| getDestroySpeed 默认 | 1.0f | Item.h:267-269 |
| getAttackDamage 默认 | 1 | Item.h:303-305 |
| getUseDuration 默认 | 0 | Item.h:261-263 |
| getLevelDataForAuxValue 默认 | 0 | Item.h:279-281 |
| mineBlock 默认 | false（不消耗耐久） | Item.h:299-301 |
| hurtEnemy 默认 | 无操作 | Item.h:296-297 |
| canDestroySpecial 默认 | false | Item.h:307-309 |
| isFood/isArmor 默认 | false | Item.h:327-333 |
| getUseAnimation 默认 | none | UseAnim.h + Item.h:377 |

### 2.2 Tier 表（源 Item.cpp:11-15，构造 (level, uses, speed, damage)）

| Tier | level | uses | speed | damageBonus |
|---|---|---|---|---|
| WOOD | 0 | 59 | 2.0f | 0 |
| STONE | 1 | 131 | 4.0f | 1 |
| IRON | 2 | 250 | 6.0f | 2 |
| EMERALD | 3 | 1561 | 8.0f | 3 |
| GOLD | 0 | 32 | 12.0f | 0 |

### 2.3 ItemCategory（源 ItemCategory.h:6-10）

Structures=1、Tools=2、FoodArmor=4、Decorations=8、Mechanisms=16。

### 2.4 家族行为

| 家族 | 构造派生 | getDestroySpeed | hurtEnemy | mineBlock | getAttackDamage | 其他 |
|---|---|---|---|---|---|---|
| DiggerItem | speed=tier.speed；maxStack=1；maxDamage=tier.uses；attackDamage=base+tier.damageBonus | hasTile(tile)→speed else 1 | hurt(2) | hurt(1)，true | attackDamage | isHandEquipped=true |
| WeaponItem | maxStack=1；maxDamage=tier.uses；damage=4+tier.damageBonus | tile==web→15 else 1.5 | hurt(1) | hurt(2)，true | damage | isHandEquipped=true；getUseDuration=72000；canDestroySpecial=web |
| HoeItem | maxStack=1；maxDamage=tier.uses（非 Digger 子类） | 默认 1 | 默认无 | 默认 false | 默认 1 | isHandEquipped=true |
| ShearsItem | maxStack=1；maxDamage=238 | web|leaves→15；cloth→5；else 1 | 默认 | leaves|web→hurt(1)，true | 默认 1 | canDestroySpecial=web |
| FoodItem | nutrition/isMeat/saturationModifier=0.6 默认；canAlwaysEat=false；maxStack=64 | 默认 | 默认 | 默认 | 默认 1 | isFood=true；getUseDuration=32=(int)(20*1.6)；getUseAnimation=eat |
| BowlFoodItem | FoodItem(id,n,false)+maxStack=1 | 同 Food | 同 Food | 同 Food | 默认 | useTimeDepleted 后剩余物 bowl |
| ArmorItem | defense=material.protection[slot]；maxDamage=healthPerSlot[slot]*mult；maxStack=1 | 默认 | 默认 | 默认 | 默认 1 | isArmor=true；modelIndex=icon 参数 |

healthPerSlot = {11, 16, 15, 13}（ArmorItem.cpp:31-34）。
ArmorMaterial（ArmorItem.cpp:66-88，构造 (durabilityMultiplier, p0..p3)）：
CLOTH(5, 1,3,2,1)；CHAIN(15, 2,5,4,1)；IRON(15, 2,6,5,2)；GOLD(7, 2,5,3,1)；DIAMOND(33, 3,8,6,3)。

Digger 子类 tile 布尔表（setTiles，`_bTiles[tile->id]=true`）：

| 子类 | base | tiles |
|---|---|---|
| Pickaxe | 2 | stoneBrick(4), stoneSlab(43), stoneSlabHalf(44), rock(1), sandStone(24), mossStone(48), ironOre(15), ironBlock(42), coalOre(16), goldBlock(41), goldOre(14), emeraldOre(56), emeraldBlock(57), ice(79), lapisOre(21), lapisBlock(22), redStoneOre(73), redStoneOre_lit(74) |
| Shovel | 1 | grass(2), dirt(3), sand(12), gravel(13), topSnow(78), snow(80), clay(82), farmland(60) |
| Hatchet | 3 | wood(5), bookshelf(47), treeTrunk(17), chest(54), stoneSlab(43), stoneSlabHalf(44) |

Pickaxe::getDestroySpeed（PickaxeItem.cpp:40-46）：material metal||stone→speed else super。
Hatchet::getDestroySpeed（HatchetItem.cpp:21-27）：material wood→speed else super。
Shovel::getDestroySpeed：无 override（走 DiggerItem hasTile 路径）。
Pickaxe::canDestroySpecial（PickaxeItem.cpp:26-38）：obsidian(49)→tier==3；emeraldBlock/emeraldOre→tier>=2；goldBlock/goldOre→tier>=2；ironBlock/ironOre→tier>=1；lapisBlock/lapisOre→tier>=1；redStoneOre/lit→tier>=2；material stone/metal→true。
Shovel::canDestroySpecial（ShovelItem.cpp:19-23）：topSnow(78)/snow(80)→true。

### 2.5 注册表（源 Item.cpp:168-288 顺序 + Tile.cpp:279-299）

普通物品 95 个（id=256+参数；icon=col+row*16；descId 为 setDescriptionId 存储值）：
完整清单由 golden `item/cases.json` 的 `registry` 锁定（每项含 id/kind/icon/category/maxStack/maxDamage/字段参数），
本卡登记源行号锚点：Item.cpp:168-288。注释掉的注册（apple_gold 66、bucket 69-71、minecart 72/86/87、
saddle 73、redStone 75、boat 77、milk 79、cake 98、diode 100、fishingRod 90、fish 93/94、record 2000/2001）
**不注册**（源为 NULL）。

特殊 TileItem 8 个（Tile.cpp:279-287，id<256）：

| id | kind | maxDamage | stackedByData | category | descId |
|---|---|---|---|---|---|
| 35 cloth | ClothTileItem | 0 | true | Structures | cloth |
| 17 treeTrunk | AuxDataTileItem(parent=17) | 0 | true | Structures | log |
| 98 stoneBrickSmooth | AuxDataTileItem(parent=98) | 0 | true | Structures | stonebricksmooth |
| 44 stoneSlabHalf | StoneSlabTileItem | 见 StoneSlabTileItem.h | - | Structures | stoneSlab |
| 6 sapling | SaplingTileItem | 0 | true | Structures | sapling |
| 18 leaves | LeafTileItem | 0 | true | Decorations | leaves |
| 24 sandStone | AuxDataTileItem(parent=24) | 0 | true | Structures | sandStone |
| 155 quartzBlock | AuxDataTileItem(parent=155) | 0 | true | Structures | quartzBlock |

默认补全循环（Tile.cpp:289-299）：i<256 且 Tile::tiles[i] 非空且 Item::items[i] 为空 →
TileItem(i-256)，category = tile.category，maxStack=64，maxDamage=32（TileItem 无 setMaxDamage）。
tile→category 对照随 golden 锁定（源 Tile.cpp:161-268 的 setCategory；netherrack(87)/invisible_bedrock(95)/
grass_carried(253)/info_reserved6(255) 未设置 → -1）。

### 2.6 对拍用例（golden item/cases.json）

- `registry`：全部注册项（含默认补全循环产物），字段 id/kind/icon/category/max_stack/max_damage/kind 参数；
- `behavior`：Digger/Weapon/Shears 的 getDestroySpeed（tool × tile 组合）、getAttackDamage、
  canDestroySpecial、hurtEnemy/mineBlock 耐久变化（经 ItemInstance.hurt 路径在 026 卡继续）。

## 3. 源行为笔记

- `Item::initItems` 用 `items[id]=this` 注册（Item.h:225）；重复 id 仅 printf 警告不中断（Item.h:221-223）。
- `TileItem` 构造读 `Tile::tiles[id+256]->getTexture(2)`（TileItem.h:27）——icon 依赖 tile 纹理表，
  本卡不动 tile 表；Rust 侧 TileItem icon 记 None 并登记差异（见 §6）。
- `BowlFoodItem::useTimeDepleted` 把实例替换为 bowl（BowlFoodItem.h:18-22）——涉及 ItemInstance 构造，
  026 卡实装，本卡只记录字段。
- `CoalItem` 的 getDescriptionId 依赖 `ICON_DESCRIPTION_PREFIX`（值在 Item.cpp 头部定义）。

## 4. 映射设计

- 形态：`struct ItemDef` + `enum ItemKind`（决策树：数据表型实体 → 表驱动；虚函数族 → enum + match）。
- Tier 为 `pub struct Tier` + `pub static TIERS`（WOOD/STONE/IRON/EMERALD/GOLD）。
- 注册表：`pub fn init_items() -> [Option<ItemDef>; 512]`（index=id，与 C++ items[512] 同构）；
  查询 `items_get(table, id)`。
- Digger tiles：`[bool; 256]` 复刻 `_bTiles`。
- 物品对 tile 材质/metal/stone 的判定经 `crate::tile_table` 查询（既有 89 表 + material）。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [x] golden `item/cases.json`：registry 95 普通物品 + 8 特殊 TileItem + 81 默认 TileItem（共 184 项）全对拍；
- [x] golden behavior：657 个 getDestroySpeed/canDestroySpecial/attackDamage 用例全对拍；
- [x] 变异测试 7 个注入缺陷全部捕获（Tier speed 交叉、Pickaxe base 2→3、Weapon +4 基数、
      Armor healthPerSlot 换位、默认补全循环漏 special-8、Shears cloth 5→15、Weapon 15/1.5 写反、
      obsidian 判定 == vs >=）；
- [x] fmt / clippy / test / verify.py 全绿（`mc-core`/`mc-world`/`mc-client`/`mc-render` 受影响面全绿；
      gpu_render 两基线在本机环境死锁，与本卡无关，已如实记录）；
- [x] 无行为差异（差异记录见 §6）。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| TileItem icon | Tile::tiles[id].getTexture(2) | -1 占位（待 tile 纹理卡） | tile 纹理表未移植；icon 仅渲染用，不影响逻辑行为 |
| getDescriptionId 前缀 | ICON_DESCRIPTION_PREFIX（"item."，Item.cpp:6）拼接 | 直接存拼接后的完整 id | 等价（存储值即拼接结果） |
| 材质比较 | tile->material 指针比较 | tile id → 材质名比较（MATERIAL_NAME_OF_TILE） | Rust Material 值相等不足以区分实例（SNOW 与 STONE 字段全同）；按名字复刻指针身份 |
| TileItem 族 getIcon(aux)/getLevelDataForAuxValue | 查 tile 纹理/aux 位（AuxDataTileItem=aux、LeafTileItem=aux\|PERSISTENT_LEAF_BIT 等） | 未实现（026/027 卡随 ItemInstance 落地） | 依赖 tile 纹理与 LeafTile 常量，属放置/渲染路径 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden 生成 | `python tools/golden/extract_items.py` → item_table.rs（184 项）+ tests/golden/item/cases.json（184 entries + 657 behavior）；锚点断言全过（tile 映射 36 项、Pickaxe/Shovel/Hatchet tiles 表、Tier/ArmorMaterial、initItems 95 注册） |
| golden 校验 | `python tools/golden/verify.py` 通过（files=167, inputs=1, generator=golden@PORT-WORLD-025） |
| 对拍测试 | `cargo test -p mc-world --test golden_item`：12/12 通过（registry 全字段 + kind 形态 + behavior 657 用例 + 源锚点抽查 + 7 变异） |
| fmt | `cargo fmt --all -- --check` 通过 |
| clippy | `cargo clippy --workspace --all-targets -- -D warnings` 通过（0 warning） |
| test | `cargo test --workspace -- --skip offscreen_`：183 套件 / 488 用例全绿 0 失败 |
| 环境 | Windows / rustc 1.98.1 / golden-gen MSVC Release（/utf-8 /fp:strict） |
| 已知环境问题 | gpu_render.rs 的 offscreen_alpha_test/opaque 两基线在本机死锁（>20 分钟无进展），与 PORT-RENDER-010 既有测试相关、与本卡无关；用 --skip offscreen_ 跳过并如实记录，未改动该测试 |

## 8. 风险与开放问题

- RESOLVED-1：StoneSlabTileItem 构造确认为 setMaxDamage(0)+setStackedByData(true)（StoneSlabTileItem.h:17-22）。
- RESOLVED-2：ICON_DESCRIPTION_PREFIX = "item."（Item.cpp:6）。
- RISK-1：Tier 为 C++ 引用字段（const Tier&），Rust 用 Copy 表值——无别名问题；GOLD level=0 与 WOOD 同级（影响 Pickaxe canDestroySpecial），变异测试已覆盖。
- OPEN-Q-3：默认补全循环的 TileItem category 取自 tile 的 category（Tile.cpp:293）；tile category 表由本卡提取（TILE_CATEGORY），后续 tile 纹理/Entity 卡如需 tile category 应复用 item_table 的提取逻辑或下沉到 extract_tiles.py。
