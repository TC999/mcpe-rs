---
id: PORT-CLIENT-037
title: 合成屏：分类/面板布局 + 配方可造性与 aux 汇总（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/crafting_screen.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_crafting_screen.rs
  - tests/golden/gui/crafting_screen.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-037.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/crafting/PaneCraftingScreen.cpp
  - cpp/handheld/src/client/gui/components/ItemPane.h
  - cpp/handheld/src/world/item/Item.cpp
depends_on: [PORT-CLIENT-036]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-037 · 合成屏

## 1. 目标

移植 `PaneCraftingScreen` 的可测逻辑：分类/合成/关闭按钮与滚动面板布局、结果名的排序前缀、
分类位掩码归属，以及 `recheckRecipes` 的「库存统计 + 配方可造性 + aux 任意汇总」。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 布局：`buttonHeight=(h-16)/max(numCat,4)`、分类/合成/关闭/面板矩形 | ✅ |
| `addItem`：羊毛 `Wool ` 前缀、染料 `ZDye ` 前缀 | ✅ |
| 分类归属：`bitmask & category` | ✅ |
| `recheckRecipes`：inventoryCount、每项材料需求统计、可造性、aux=任意 的 0..15 汇总 | ✅ |
| `craftSelectedItem`、配方选择、`ItemPane` 渲染 | ❌ 依赖背包操作与 Item 渲染 |

## 3. 行为规格（Spec）

    布局：buttonHeight = (h-16)/max(numCat,4)；分类按钮 (4, 4+c*(1+bh), bh×bh)；
      craftW = 100-8；craft x = w-100+(100-craftW)/2-1、y=20、62 高；
      面板 x = bh+8、y=6、w = w-(bh+8)-100、h = h-8-4
    addItem：结果 id==35（布）→ 前缀 Wool；==351（染料）→ 前缀 ZDye
    分类归属：item.category<0 不进；否则凡 (bitmask & category)!=0 的类别都加入
    recheckRecipes：inventoryCount = getCount(idFor(result))；每项材料 has 按 aux 规则统计；
      当 !isAnyAuxValue(id) 且配方 aux==-1 → 汇总 aux 0..15；has<count → canCraft=false

**易错点**：inventoryCount 对结果物品也用 `getIdForItemInstance`（any-aux 编码），物品 id 会用 `id*512-1`；
aux 汇总分支只在「物品 aux 有意义」且「配方任意」时进入。

## 4. 映射设计

- `setup_positions` + `sort_text` + `assign_categories` + `recheck_recipes` + `CraftItem`/`CraftState`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：3 组布局 + 3 组排序前缀 + 4 组分类 + 5 组 recheck；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/crafting_screen.json`：布局、排序前缀、分类、recheck（含布 aux 汇总与物品 any-aux）全部一致 |
| 变异测试 | **8/8 捕获**（分类按钮 x/y、合成按钮宽/x、面板高、羊毛/染料前缀、可造判据、inventoryCount 编码），`build/mutate_crafting_screen.py` |
| 关键发现 | 「aux 汇总缺 any-aux 判据」与「分类负判据」均为**等价变异**：`id_for_item_instance(any-aux)` 恒为 `id*512-1` 使汇总等价于单查；`category=0` 与任何 bitmask 无交集 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `craftSelectedItem`/背包操作 | 真实合成 | 未实现 | 依赖物品与容器系统 |
| `ItemPane` 渲染 | GL | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：GL/触摸后端接线与 `Minecraft::render` 装配。
