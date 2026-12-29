---
id: PORT-WORLD-029
title: Recipes 配方注册表（Recipe/Shaped/Shapeless + 全量配方表 + 修复合并，L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/recipes.rs
  - crates/mc-world/tests/golden_recipes.rs
  - tests/golden/item/recipes_cases.json
  - tools/golden/extract_recipes.py
source_files:
  - cpp/handheld/src/world/item/crafting/Recipes.h
  - cpp/handheld/src/world/item/crafting/Recipes.cpp
  - cpp/handheld/src/world/item/crafting/Recipe.h
  - cpp/handheld/src/world/item/crafting/ShapedRecipe.h
  - cpp/handheld/src/world/item/crafting/ShapelessRecipe.h
  - cpp/handheld/src/world/item/crafting/ToolRecipes.cpp
  - cpp/handheld/src/world/item/crafting/WeaponRecipes.cpp
  - cpp/handheld/src/world/item/crafting/OreRecipes.cpp
  - cpp/handheld/src/world/item/crafting/FoodRecipes.h
  - cpp/handheld/src/world/item/crafting/ArmorRecipes.cpp
  - cpp/handheld/src/world/item/crafting/StructureRecipes.h
  - cpp/handheld/src/world/item/crafting/ClothDyeRecipes.h
  - cpp/handheld/src/world/level/tile/StoneSlabTile.h
  - cpp/handheld/src/world/level/tile/SandStoneTile.h
  - cpp/handheld/src/world/level/tile/QuartzBlockTile.h
  - cpp/handheld/src/world/level/tile/ClothTile.h
depends_on: [PORT-WORLD-026]
equivalence: L1
estimate: 2d
---

## 1. 目标

移植合成系统：`Recipe` 基类语义（ANY_AUX_VALUE、isAnyAuxValue）、`ShapedRecipe`
（3×3 偏移 × 左右翻转匹配、assemble、getCraftingSize）、`ShapelessRecipe`（逐格消耗 +
tempList 移除匹配）、`Recipes` 注册表（addShaped/addShapeless 的 char→ItemInstance 映射、
tile 型 aux=-1）、全量配方表（ToolRecipes 21 / WeaponRecipes 7 / OreRecipes 8 / FoodRecipes 3 /
ArmorRecipes 16 / StructureRecipes 11 / ClothDyeRecipes 19 / Recipes.cpp 直注册 34 ≈ **119 条**）、
`getRecipeFor`（count==0 宽松匹配）与 `getItemFor` 的**两件同 id 可消耗物品修复合并**。

匹配逻辑与 mc-client 的 crafting_match.rs（PORT-CLIENT-036）为独立实现；world 层为本卡权威版。

## 2. 行为规格（Spec）

### 2.1 ShapedRecipe（源 ShapedRecipe.h:43-93）

- matches：xOffs∈[0,3-width]、yOffs∈[0,3-height] 双循环，每偏移试 true/false 翻转；
  私有 matches(xOffs,yOffs,xFlip)：xFlip 时 expected = recipeItems[(width-xs-1)+ys*width]；
  空对空 continue；单空失配 false；id 不等 false；expected.aux != ANY 且 != item.aux → false。
- assemble：ItemInstance(result.id, result.count, result.aux)。
- getCraftingSize：width<=2 && height<=2 → SIZE_2X2(0)，否则 SIZE_3X3(1)。

### 2.2 ShapelessRecipe（源 ShapelessRecipe.h:33-75）

- matches：遍历 3×3 格；非空格须在 ingredients 中找到 id 相同且（ingredient.aux==ANY 或 aux 相等）
  的成分；命中后从 tempList erase **首个与 ingredient 相等的元素**（ItemInstance operator==：
  id/aux/count 全等）；全部格处理完 → tempList.empty()。
- getCraftingSize：ingredients.size()>4 → 3X3，否则 2X2。

### 2.3 addShapedRecipe 映射（源 Recipes.cpp:473-516）

char→ItemInstance：type.item → ItemInstance(item)；type.tile → ItemInstance(tile,1,**ANY_AUX=-1**)；
type.itemInstance → 原值。空行拒绝（LOGE）。

### 2.4 getRecipeFor（源 :571-583）

遍历；result.id 不等 continue；`(result.count==0 && aux 相等) || (count/aux 全等)` → 返回首条。

### 2.5 getItemFor 修复合并（源 :607-636）

合成格中恰 2 件物品且 id 相同、count 均 1、canBeDepleted（maxDamage>0 且 !stackedByData）→
remaining1+remaining2 + maxDamage*10/100 为修复耐久；resultDamage = maxDamage - remaining（<0 钳 0）；
返回 ItemInstance(id, 1, resultDamage)。否则遍历 recipes → matches → assemble；无 → 空实例。

### 2.6 配方表（119 条，按源注册顺序）

| 组 | 条数 | 内容 |
|---|---|---|
| Recipes.cpp 直注册 | 34 | paper/book/fence/fenceGate/bookshelf/snow/clay/redBrick/lightGem/cloth/tnt/slab×6/ladder/door_wood/trapdoor/sign/sugar/wood/stick/torch×2（coal 与 charcoal）/bowl/flintAndSteel/bread/stairs×5/painting/bed/netherReactor |
| ToolRecipes | 21 | 4 形状（镐/锹/斧/锄）× 5 材料（wood/stoneBrick/ironIngot/emerald/goldIngot）+ shears |
| WeaponRecipes | 7 | 剑 1 形状 × 5 材料 + bow + arrow×4 |
| OreRecipes | 8 | gold/iron/emerald/lapis 块 ⇄ 锭 双向 4×2 |
| FoodRecipes | 3 | mushroomStew（shapeless 蘑菇1+蘑菇2+碗）、melon（9 melon）、seeds_melon |
| ArmorRecipes | 16 | 头/胸/腿/靴 × leather(cloth)/ironIngot/diamond(emerald)/goldIngot（chain 被注释） |
| StructureRecipes | 11 | chest/furnace/workBench/stonecutter/sandStone/sandStone(SMOOTH)/sandStone(HERIO)/stoneBrickSmooth/thinGlass/netherBrick/quartzBlock |
| ClothDyeRecipes | 19 | cloth 染色 11（排除 BLACK/BROWN/SILVER/GRAY/WHITE）+ flower→YELLOW×2 + bone→WHITE×3 + pink/orange/lime/light_blue/cyan/purple/magenta |

tile 型成分 aux=ANY(-1)；结果 aux：slab 用 StoneSlabTile 常量（STONE=0/SAND=1/WOOD=2/COBBLE=3/BRICK=4/SMOOTH=5）、
sandStone 用 TYPE_SMOOTHSIDE=2/TYPE_HEIROGLYPHS=1、quartz 用 TYPE_DEFAULT=0、cloth 染色用
ClothTile::getTileDataForItemAuxValue = ~dye & 0xf。

## 3. 源行为笔记

- Shapeless 的 tempList erase 用 operator==（id/aux/count 全等）——同 id 同 aux 但 count 不同的
  两份成分只会 erase 一份（首个），第二格同成分会失配。
- ShapedRecipe 的空对空 continue：模式外区域必须为空格。
- 修复合并的 10% 是 `maxDamage * 10 / 100`（整数除法截断）。
- 符号常量：StoneSlabTile(STONE=0/SAND=1/WOOD=2/COBBLE=3/BRICK=4/SMOOTH=5)、
  SandStoneTile(HEIROGLYPHS=1/SMOOTHSIDE=2)、QuartzBlockTile(DEFAULT=0/CHISELED=1/LINES=2)、
  ClothTile::getTileDataForItemAuxValue=~aux&0xf、DyePowderItem 颜色常量（BLACK=0/RED=1/GREEN=2/
  BROWN=3/BLUE=4/PURPLE=5/CYAN=6/SILVER=7/GRAY=8/PINK=9/LIME=10/YELLOW=11/LIGHT_BLUE=12/
  MAGENTA=13/ORANGE=14/WHITE=15）。

## 4. 映射设计

- `pub enum RecipeKind { Shaped{...}, Shapeless{...} }` + `pub struct Recipe`；
  `Stack` 用 (id, count, aux) 三元组（mc-world 层权威表示）。
- `Recipes::init() -> Recipes`；`matches(grid: &[Option<ItemInstance>; 9])`；
  `get_recipe_for(result)`；`get_item_for(grid)`（含修复合并）。
- `ItemPack::getMaxMultipliesOf` 属最大合成次数（客户端合成按钮用），本卡一并移植
  （ItemPack.add/getCount/getMaxMultipliesOf，源 Recipe.cpp:5-54）。
- golden：recipes_cases.json（注册表摘要 + matches/repair 用例），extract_recipes.py 同源生成。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden 注册表摘要（每条 result/成分）与 Rust 表全对拍（119 条）；
- [ ] golden matches 用例 ≥10 组（shaped 含翻转/偏移、shapeless tempList、ANY_AUX tile 成分）全对拍；
- [ ] 修复合并用例 ≥4 组（部分耐久/超限钳 0/不可消耗拒绝/不同 id 拒绝）；
- [ ] 变异测试 ≥6 个（翻转漏试、tempList erase 语义错、ANY_AUX 判断反、修复合并 10% 丢失、
      getRecipeFor 宽松匹配丢 aux、clothTile 取反漏）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| matches 参数 | CraftingContainer*（getItem(x,y)） | &[Option<ItemInstance>; 9] | 合成格数据层等价；容器宿主留后续 |
| getResultItem 的拷贝 | 返回值复制 | Copy 值 | 等价 |
| getMaxCraftCount | ItemPack 乘数 | 移植 | 客户端合成按钮依赖 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | tests/golden/item/recipes_cases.json：123 条配方注册表摘要（result/cells/ingredients）；manifest files=168 |
| 提取器 | extract_recipes.py：直注册 37（Recipes.cpp 语句解析）+ Tool 21/Weapon 7/Ore 8/Food 3/Armor 16/Structure 11/ClothDye 19（模板循环展开）；锚点断言 27 项（id 映射/tile 名/形状表） |
| 对拍测试 | `cargo test -p mc-world --test golden_recipes`：8/8 通过（注册表 123 条全对拍 + shaped 匹配行为 + shapeless + 修复合并 + getRecipeFor + ItemPack + 6 变异） |
| 变异测试 | 6/6 捕获：flip 漏试（hatchet 翻转布局）、ANY_AUX 判断反（bookshelf wood 成分）、修复合并 10% 丢失、修复合并单件触发、shapeless erase 语义、getRecipeFor aux 门 |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 关键发现 | 提取器参考实现的 isStackable 条件误建模（count≤0 vs aux≤0）被 Rust 实现对拍抓出（同 027 卡） |
| 关键发现 | shaped 匹配的 grid 行优先索引：合成格 slot=x+y*3，配方格 idx=xs+ys*width；翻转读 (width-xs-1)+ys*width |
| 已知未覆盖 | getMaxCraftCount 经 ItemPack 移植（单测）；shapeless 的 assemble 返回原始 result（源一致） |
