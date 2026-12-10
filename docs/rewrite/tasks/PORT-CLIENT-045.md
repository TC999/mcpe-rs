---
id: PORT-CLIENT-045
title: 物品堆叠判定：isStackable/耐久之归类（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/stackable.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_stackable.rs
  - tests/golden/client/stackable.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-045.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/item/ItemInstance.cpp
depends_on: [PORT-CLIENT-041]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-045 · 物品堆叠判定

## 1. 目标

移植 `ItemInstance` 的堆叠判定：实例 `isStackable()`、静态 `isStackable(a,b)`、`isDamageableItem`、`isStackedByData`。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `instance_is_stackable`：`maxStack>1 && (!damagable || !damaged)` | ✅ |
| 静态 `is_stackable`：id 相同、b 可堆叠、按 aux 匹配 | ✅ |
| `is_damageable`/`is_damaged`/`is_stack_by_data` | ✅ |
| 物品注册表、aux 语义 | ❌ 依赖 Item 未移植 |

## 3. 行为规格（Spec）

    isDamageableItem = maxDamage > 0；isDamaged = damage > 0
    instance_isStackable = maxStack > 1 && (!isDamageableItem || !isDamaged)
    isStackable(a, b)：a/b 非空 && a.id==b.id && b.instance_isStackable()
      && (!b.isStackedByData() || a.aux==b.aux)

**易错点**：`!damagable || !damaged` 中只要未损坏就 true（非耐久未损坏可堆叠）；
按 aux 堆叠时 aux 必须相同，否则忽略 aux。

## 4. 映射设计

- `ItemStackData` + `is_stackable`（实例/静态）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：inst 6 组 + static 6 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/stackable.json`：实例/静态堆叠判定全部一致 |
| 变异测试 | **7/7 捕获**（damageable、isDamaged、实例单格、静态 id、忽略堆叠/aux、a 空），`build/mutate_stackable.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 物品注册表 | 全局表 | 字段输入 | Item 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：`Item` 各子类物品行为（食物/工具/耐久）的 useOn。
