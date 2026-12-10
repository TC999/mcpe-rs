---
id: PORT-CLIENT-044
title: 挂画放置：方向映射与存活分支（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/hanging_item.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_hanging.rs
  - tests/golden/client/hanging.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-044.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/item/HangingEntityItem.cpp
  - cpp/handheld/src/world/Direction.cpp
depends_on: [PORT-CLIENT-043]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-044 · 挂画放置

## 1. 目标

移植 `HangingEntityItem::useOn` 的放置逻辑：上下方向失败、`FACING_DIRECTION` 面→方向映射、
`survives` 分支与物品消耗。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `facing_dir`：`FACING_DIRECTION[6]` 面→方向映射 | ✅ |
| `hanging_use_on`：上下失败、survives、消耗 | ✅ |
| 实体创建/删除、`survives` 计算 | ❌ 依赖 Level 实体系统 |

## 3. 行为规格（Spec）

    FACING_DIRECTION = {UNDEFINED, UNDEFINED, NORTH, SOUTH, WEST, EAST}（face 2-5）
    hanging_use_on：面非 2-5 → 失败；!survives → 成功但不消耗；survives → 成功并消耗

**易错点**：上下方向（0/1）的映射是 UNDEFINED，先排除；
客户端分支（删除实体 vs 服务端添加）**返回相同**，是等价路径，不影响返回值。

## 4. 映射设计

- `facing_dir` + `hanging_use_on`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：面映射 6 组 + hanging 6 组；
2. 变异测试：≥5 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/hanging.json`：面映射、上下失败、survives 分支全部一致 |
| 变异测试 | **5/5 捕获**（两个面映射、上下未排除、不 survives、返回），`build/mutate_hanging.py`；`client_side` 分支为等价变异已剔除 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 实体创建/删除 | 真实实体系统 | 未实现 | Level 后端未接线 |
| 客户端 vs 服务端 | 删除/添加实体 | 返回相同 | 不影响返回值 |

## 8. 开放问题

- **OPEN-Q-1**：其余物品子类（Painting、Hoe 已覆盖、Tool 等）的 useOn。
