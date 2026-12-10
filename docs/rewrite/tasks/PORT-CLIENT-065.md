---
id: PORT-CLIENT-065
title: 液体流动向量（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/liquid_flow.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_liquid_flow.rs
  - tests/golden/client/liquid_flow.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-065.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/LiquidTile.h
depends_on: [PORT-CLIENT-064]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-065 · 液体流动向量

## 1. 目标

移植 LiquidTile::getFlow 的 4 方向流动求和、下落加速、归一化。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 4 方向深度求和（t<0 检查下方） | ✅ |
| 下落加速（data>=8 且有可渲染面 → normalized + (0,-6,0)） | ✅ |
| 归一化 | ✅ |
| getRenderedDepth/shouldRenderFace | ❌ 依赖 Level 未移植 |

## 3. 行为规格（Spec）

    每方向：t>=0 → dir=t-mid；t<0 且未阻挡 → 检查下方，dir=bt-(mid-8)；
    flow += dir*方向向量；data>=8 且有渲染面 → normalized + (0,-6,0)；最后归一化

**易错点**：下方液体的 dir 用 bt-(mid-8)；归一化会掩盖 magnitude 差异，需 x/z 不对称方向才可区分公式。

## 4. 映射设计

- `liquid_flow`（mid/depths/below/blocks/data_ge8/any_render_face）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组流动；
2. 变异测试：≥3 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/liquid_flow.json：4 方向流动/下落/无流动全部一致 |
| 变异测试 | 5/5 捕获（dir 公式、上方 dir、下落 y、blocks 判据、归一化） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 深度/面检测 | Level 查询 | 数组输入 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：液体蔓延与下落物理的 tick。
