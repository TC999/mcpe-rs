---
id: PORT-CLIENT-112
title: 方块更新传播（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/neighbor_update.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_neighbor_update.rs
  - tests/golden/client/neighbor_update.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-112.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-CLIENT-111]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-112 · 方块更新传播

## 1. 目标

移植 updateNeighborsAt 的 6 邻居通知顺序、lightColumnChanged 的列范围规范化、neighborChanged 的早退条件。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 6 邻居顺序：(-X, +X, -Y, +Y, -Z, +Z) | ✅ |
| 列范围 `y0 > y1` 时交换 | ✅ |
| 早退：`noNeighborUpdate || isClientSide` | ✅ |
| 实际 neighborChanged 回调与光照更新 | ❌ 依赖 Tile/Level |

## 3. 行为规格（Spec）

    neighbor_positions(x,y,z) = [(x-1,y,z), (x+1,y,z), (x,y-1,z), (x,y+1,z), (x,y,z-1), (x,y,z+1)]
    normalize_y_range(y0,y1)：若 y0 > y1 则交换（保证有序）
    neighbor_update_enabled = !(noNeighborUpdate || isClientSide)

**易错点**：邻居顺序是**逐轴成对**（先 X 两个方向、再 Y、再 Z），不是按坐标轴优先级或符号排序；
列范围交换是**只交换 y**（x/z 不变）。

## 4. 映射设计

- NEIGHBOR_OFFSETS + neighbor_positions + normalize_y_range + neighbor_update_enabled
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：3 组邻居顺序 + 4 组列范围 + 4 组早退；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/neighbor_update.json：11 组顺序/范围/早退全部一致 |
| 变异测试 | **9/9 捕获**（三轴对调、X/Y 换序、y 符号、范围交换两处、早退两处） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| neighborChanged 回调 | Tile 虚函数 | 未实现 | 依赖 Tile |

## 8. 开放问题

- **OPEN-Q-1**：setTileAndDataNoUpdate 的返回值语义（是否变化）。
