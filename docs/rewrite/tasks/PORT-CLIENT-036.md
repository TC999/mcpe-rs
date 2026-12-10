---
id: PORT-CLIENT-036
title: 合成匹配：有序配方偏移×翻转 / 无序配方消耗（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/crafting_match.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_crafting.rs
  - tests/golden/client/crafting.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-036.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/item/crafting/ShapedRecipe.h
  - cpp/handheld/src/world/item/crafting/ShapelessRecipe.h
  - cpp/handheld/src/world/item/ItemInstance.cpp
depends_on: [PORT-CLIENT-035]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-036 · 合成匹配

## 1. 目标

移植配方匹配的两个算法：`ShapedRecipe` 的「3×3 偏移 × 左右翻转」匹配与 `ShapelessRecipe` 的
「逐格消耗临时材料表」匹配，以及 `getCraftingSize` 的 2×2 / 3×3 判定。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 有序匹配（4 种偏移 × 2 翻转，`-4` 越界判空） | ✅ |
| `ANY_AUX_VALUE = -1` 的通配 aux 语义 | ✅ |
| 无序匹配（按 id+aux 找材料、按 `==` 移除、最后要求清空） | ✅ |
| `size()` / `getCraftingSize()` | ✅ |
| 配方表注册、`assemble` 的产物构造、合成格容器 | ❌ 依赖 Item/Tile 注册 |

## 3. 行为规格（Spec）

    有序：for xOffs in 0..=3-w、yOffs in 0..=3-h，先试左翻再试右翻；
      每格计算 expected（越界为空）；一方空指针而另一方非空 → false；
      id 必须相等；expected.aux != -1 时必须与 item.aux 相等
    无序：遍历 3×3 每格；非空则在 ingredients 中找 id+aux 匹配项（aux=-1 通配），
      找到后从 temp 中按 ItemInstance::operator==（id+aux+count）移除一项；找不到 → false；
      最后要求 temp 为空
    getCraftingSize：有序 w<=2&&h<=2 → 2×2；无序 ingredients.size()>4 → 3×3

**易错点**：有序匹配**先翻转后不翻转**（顺序影响极少数短路但不影响布尔结果）；
无序的移除按 `==`（含 **count**）匹配；`isNull = (id|count|aux)==0`。

## 4. 映射设计

- `ItemStack`（`is_null`/`equals`）+ `Grid = [Option<ItemStack>;9]` + 两个 `*Recipe`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：有序 5 组（正位/翻转/偏移/错料/多余）+ aux 3 组 + 无序 6 组 + 尺寸 4 项；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/crafting.json`：18 项断言全部一致 |
| 变异测试 | **10/10 捕获**（偏移上界、未试翻转、翻转索引、空指针判据、aux 通配、temp 未清空、不匹配未返回、无序 aux 通配、2×2 判定、无序尺寸阈值），`build/mutate_crafting.py` |
| 关键发现 | 「temp 按 == 移除」与「按首个非空移除」在**只含材料克隆**的模型下等价（移除次数固定），已剔除并记录 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 配方注册与 `assemble` | `ItemInstance`/`Item` 全局表 | 未实现 | 物品注册未移植 |

## 8. 开放问题

- **OPEN-Q-1**：`CraftingContainer` 与合成屏装配。
