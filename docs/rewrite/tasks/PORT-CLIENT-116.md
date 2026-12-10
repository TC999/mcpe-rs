---
id: PORT-CLIENT-116
title: 背包层攻击/破坏汇总（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/inventory_tool.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_inventory_tool.rs
  - tests/golden/client/inventory_tool.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-116.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/entity/player/Inventory.cpp
depends_on: [PORT-CLIENT-063]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-116 · 背包层攻击/破坏汇总

## 1. 目标

移植 Inventory 的 getAttackDamage / canDestroy / getDestroySpeed（选中物品汇总）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 攻击：有物品用其伤害，否则 1 | ✅ |
| 破坏：材质总可破坏 → true；否则看物品特殊能力；无物品 → false | ✅ |
| 破坏速度：仅 `id >= 256` 用物品速度，否则 1.0 | ✅ |
| 物品内部逻辑（ToolItem 等） | ❌ 由 PORT-CLIENT-046/063 覆盖 |

## 3. 行为规格（Spec）

    attackDamage = item ? item.attackDamage : 1
    canDestroy = material.alwaysDestroyable || (item ? item.canDestroySpecial : false)
    destroySpeed = (item && item.id >= 256) ? item.destroySpeed : 1.0

**易错点**：破坏速度的 **`id >= 256` 门槛**——方块物品（id<256）走 1.0，只有非方块物品（工具等）才用其速度；
canDestroy 的材质判定**优先于**物品（总可破坏直接 true）。

## 4. 映射设计

- SelectedItem + inventory_attack_damage/can_destroy/destroy_speed
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：2 组攻击 + 4 组破坏 + 4 组速度；
2. 变异测试：≥7 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/inventory_tool.json：10 组攻击/破坏/速度全部一致 |
| 变异测试 | **9/9 捕获**（攻击两处、可破坏两处、特殊判据、门槛三处、无物品兜底） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 物品内部实现 | Item::items[] 查表 | 输入结构体 | 由物品卡覆盖 |

## 8. 开放问题

- **OPEN-Q-1**：moveToSelectionSlot / linkSlot 的槽位链接。
