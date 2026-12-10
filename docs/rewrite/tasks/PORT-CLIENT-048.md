---
id: PORT-CLIENT-048
title: 物品基础属性：可消耗判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/item_attrs.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_item_attrs.rs
  - tests/golden/client/item_attrs.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-048.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/item/Item.h
depends_on: [PORT-CLIENT-045]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-048 · 物品基础属性

## 1. 目标

移植 `Item::canBeDepleted` 与 `isDamageableItem`：maxDamage 与按 aux 堆叠的关系。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `can_be_depleted`：`maxDamage>0 && !stackedByData` | ✅ |
| `is_damageable`：`maxDamage>0` | ✅ |
| 物品注册表、aux 实例语义 | ❌ 依赖 Item 未移植 |

## 3. 行为规格（Spec）

    canBeDepleted = maxDamage > 0 && !_isStackedByData
    isDamageableItem = maxDamage > 0

**易错点**：`canBeDepleted` 需**同时**满足有耐久且非按 aux 堆叠；
`isDamageable` 只看 maxDamage。

## 4. 映射设计

- `ItemAttrs`（can_be_depleted/is_damageable）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：5 组可消耗/耐久判定；
2. 变异测试：≥3 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/item_attrs.json`：可消耗/耐久判定全部一致 |
| 变异测试 | **4/4 捕获**（canBeDepleted 两种判据、忽略 stackedByData、isDamageable），`build/mutate_item_attrs.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 物品注册表 | 全局表 | 字段输入 | Item 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：物品实例 aux 值（刀/弓/药水）的 isStackedByData 语义。
