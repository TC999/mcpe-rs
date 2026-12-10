---
id: PORT-CLIENT-067
title: 液体高度计算（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/liquid_height.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_liquid_height.rs
  - tests/golden/client/liquid_height.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-067.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/LiquidTile.h
depends_on: [PORT-CLIENT-066]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-067 · 液体高度计算

## 1. 目标

移植 LiquidTile::getHeight：按深度计算液体面高度。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `d>=8 → 0` | ✅ |
| `h = (d+1)/9` | ✅ |
| 液体面渲染 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    if d >= 8 then d = 0；h = (d+1) / 9.0

**易错点**：分母是 **9**（不是 8）；`d>=8` 是下落液体归零；高度范围 (1/9, 8/9]。

## 4. 映射设计

- `liquid_height`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组深度（0/1/4/7/8/15）；
2. 变异测试：≥3 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/liquid_height.json：6 组高度全部一致 |
| 变异测试 | 4/4 捕获（阈值、归零值、分母、分子） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 液体面渲染 | 几何构建 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：液体面的顶面/侧面几何与流动纹理。
