---
id: PORT-CLIENT-046
title: 工具破坏速度：镐/武器/基类（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/tool_speed.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_tool_speed.rs
  - tests/golden/client/tool_speed.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-046.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/item/PickaxeItem.cpp
  - cpp/handheld/src/world/item/WeaponItem.h
  - cpp/handheld/src/world/item/Item.h
depends_on: [PORT-CLIENT-045]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-046 · 工具破坏速度

## 1. 目标

移植工具对材料的破坏速度：镐对金属/石头返回工具速度，武器对草返回特殊速度，基类返回 1。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `pickaxe_destroy_speed`：金属/石头 → speed，否则基类 | ✅ |
| `weapon_destroy_speed`：plant → speed，否则基类 | ✅ |
| `item_destroy_speed`：基类返回 1 | ✅ |
| 方块材料对象、工具等级 | ❌ 依赖 Tile/Material 未移植 |

## 3. 行为规格（Spec）

    镐：material 为 metal 或 stone → 返回 speed；否则返回 1
    武器：material 为 plant → 返回 speed；否则返回 1
    基类：恒返回 1

**易错点**：`Material` 是指针比较（非数字 id），用名称枚举表达；
镐只对金属/石头加速，武器只对草加速。

## 4. 映射设计

- `pickaxe_destroy_speed`/`weapon_destroy_speed`/`item_destroy_speed`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：镐 6 组 + 武器 4 组 + 基类；
2. 变异测试：≥4 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/tool_speed.json`：镐/武器/基类破坏速度全部一致 |
| 变异测试 | **5/5 捕获**（镐材料判据、镐返回基类、武器材料判据、武器返回、基类返回），`build/mutate_tool_speed.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 材料对象 | 指针 | 名称字符串 | Material 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：方块等级匹配（镐对石头的等级检查）等未实现的挖掘细节。
