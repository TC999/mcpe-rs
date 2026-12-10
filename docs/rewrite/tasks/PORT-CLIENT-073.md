---
id: PORT-CLIENT-073
title: 手持物品高度插值（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/hand_height.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_hand_height.rs
  - tests/golden/client/hand_height.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-073.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/ItemInHandRenderer.cpp
depends_on: [PORT-CLIENT-013]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-073 · 手持物品高度插值

## 1. 目标

移植 ItemInHandRenderer 的 height 插值：tick 向目标 1 步进（限 ±0.4），itemPlaced/itemUsed 归零。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| oHeight 保存旧值 | ✅ |
| height 向目标 1 插值，单帧限 ±0.4 | ✅ |
| reset（itemPlaced/itemUsed）归零 | ✅ |
| 物品变换矩阵、屏幕效果 | ❌ 依赖后端/物品 |

## 3. 行为规格（Spec）

    oHeight = height；dd = 1 - height；dd 夹到 [-0.4, 0.4]；height += dd
    itemPlaced/itemUsed：height = 0

**易错点**：步长上限是 **0.4**（每帧最多 0.4）；目标高度是 1；从高处回落走 -0.4 截断。

## 4. 映射设计

- `HandHeight`（height/o_height）+ tick/reset
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 次上升 tick + 1 次回落 + reset；
2. 变异测试：≥4 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/hand_height.json：上升/回落/reset 全部一致 |
| 变异测试 | 5/5 捕获（oHeight 保存、步长、目标、截断方向、reset） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 物品变换矩阵 | GL 调用 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：renderItem 的手部/物品摆动变换与切换动画。
