---
id: PORT-CLIENT-035
title: 物品包与 aux 编码：ItemPack 聚合 / 可复制份数 / id 编解码（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/item_pack.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_item_pack.rs
  - tests/golden/client/item_pack.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-035.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/item/crafting/Recipe.cpp
  - cpp/handheld/src/world/item/crafting/Recipe.h
depends_on: [PORT-CLIENT-034]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-035 · 物品包与 aux 编码

## 1. 目标

移植配方系统的数据基座 `ItemPack`：按 id 的计数聚合、`getMaxMultipliesOf` 的可复制份数、
`id*512 + aux` 的编解码，以及 `Recipe::isAnyAuxValue` 的方块白名单。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `add`/`getCount`/`getItemInstances`（有序） | ✅ |
| `getMaxMultipliesOf`（空需求/缺料/需求 0/截断/上限 99） | ✅ |
| `getIdForItemInstance`/`getIdForItemInstanceAnyAux`/`getItemInstanceForId` | ✅ |
| `isAnyAuxValue`（布 35/半砖 44/砂岩 24 例外） | ✅ |
| 配方表本身（`Recipes` 注册、`ShapedRecipe` 匹配） | ❌ 依赖 Item/Tile 注册，后续卡 |

## 3. 行为规格（Spec）

    add：同 id 累加；getCount：缺省 0
    getMaxMultipliesOf：需求为空 → 0；跳过 key<=0 的需求项；缺料 → 0；需求为 0 → 0；
      count = mine/need，任一项为 0 → 0；结果 = min(99, 各项 count)
    编码：id*512 + (isAnyAux ? -1 : aux)；AnyAux 版 = id*512-1
    解码：id += 256；item = id/512；aux = (id & 511) - 256
    isAnyAuxValue：id ≥ 256 → false；布/半砖/砂岩 → false；其余方块 → true

**易错点**：份数上限是 **99**（初始 `minCount = 99`）；`id<=0` 的需求项被**跳过**（不是返回 0）；
aux 编码用 **512** 进制且解码先加 256。

## 4. 映射设计

- `ItemPack`（`BTreeMap` 模拟 `std::map` 顺序）+ 四个关联函数 + `is_any_aux_value`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：聚合 1 + 份数 7 + 编码 6 + 解码 4；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/item_pack.json`：聚合结果、7 组份数、6 组编码、4 组解码全部一致 |
| 变异测试 | **11/11 捕获**（覆盖式添加、空需求、非正 id、缺料、需求 0、上限 100、白名单漏砂岩、方块判据、基数、解码偏移/掩码），`build/mutate_item_pack.py` |
| 关键发现 | `id<=0` 跳过需要**专门的 key=0 需求**用例才可观测 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `std::map` | 红黑树 | `BTreeMap` | 顺序语义一致 |
| 配方注册 | 静态初始化链 | 未实现 | 依赖 Item/Tile 注册 |

## 8. 开放问题

- **OPEN-Q-1**：`ShapedRecipe`/`ShapelessRecipe` 的匹配与形状归一化。
