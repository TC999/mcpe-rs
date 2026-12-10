---
id: PORT-CLIENT-066
title: 液体深度计算（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/liquid_depth.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_liquid_depth.rs
  - tests/golden/client/liquid_depth.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-066.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/LiquidTile.h
depends_on: [PORT-CLIENT-065]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-066 · 液体深度计算

## 1. 目标

移植 LiquidTile 的 getDepth/getRenderedDepth：材质匹配与 data>=8 归零。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| getDepth：材质不匹配 -1，否则 data | ✅ |
| getRenderedDepth：材质不匹配 -1，data>=8 归 0 | ✅ |
| 材质查询 | ❌ 依赖 Level 未移植 |

## 3. 行为规格（Spec）

    getDepth：材质 != → -1；否则 data
    getRenderedDepth：材质 != → -1；data >= 8 → 0；否则 data

**易错点**：data>=8 表示下落液体，渲染深度归 0（满格）；阈值是 $\ge$ 8 而非 $>$ 8。

## 4. 映射设计

- `liquid_depth` + `liquid_rendered_depth`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组深度（含 data 8/15）；
2. 变异测试：≥3 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/liquid_depth.json：深度/渲染深度全部一致 |
| 变异测试 | 4/4 捕获（两种材质判据、阈值、归零值） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 材质查询 | Level 调用 | 布尔输入 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：液体高度渲染（getHeight/getVisualHeight）。
