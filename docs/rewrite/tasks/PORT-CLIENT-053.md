---
id: PORT-CLIENT-053
title: 容器 setItem 堆叠上限（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/chest_set_item.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_chest_set_item.rs
  - tests/golden/client/chest_set_item.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-053.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/entity/ChestTileEntity.cpp
depends_on: [PORT-CLIENT-034]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-053 · 容器 setItem 堆叠上限

## 1. 目标

移植容器 setItem：放入物品、超上限截断、变更标记。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| item 为 NULL → 空槽并 setChanged | ✅ |
| count > maxStack → 截断 | ✅ |
| 非超上限 → 原样放入 | ✅ |
| 物品对象、容器内部 | ❌ 依赖 Item 未移植 |

## 3. 行为规格（Spec）

    items[slot] = item ? *item : ItemInstance()；item->count > getMaxStackSize() → 截断；setChanged

**易错点**：item 为 NULL 时也 setChanged；count==max 时 `>` 与 `>=` 等价。

## 4. 映射设计

- `set_item`（item_count: Option<i32>, max_stack）-> (Option<i32>, changed)
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：5 组 setItem（NULL/正常/超上限）；
2. 变异测试：≥2 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/chest_set_item.json：setItem 各分支全部一致 |
| 变异测试 | 3/3 捕获（NULL 判据、NULL changed、截断值）；`>` vs `>=` 等价已剔除 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 物品对象 | 指针 | Option<i32> | Item 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：ChestTileEntity 的完整 tick 与容器同步。
