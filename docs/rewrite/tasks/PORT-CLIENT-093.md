---
id: PORT-CLIENT-093
title: AO 邻居采样与四角组合（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/ao_sample.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_ao_sample.rs
  - tests/golden/client/ao_sample.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-093.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-092]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-093 · AO 邻居采样与四角组合

## 1. 目标

移植 blsmooth 分支的 4 主邻居 + 4 对角条件采样与 4 角平均组合。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 4 主邻居：(x-1,y,z)、(x,y,z-1)、(x,y,z+1)、(x+1,y,z) | ✅ |
| 4 对角：任一侧透明则取对角实测，否则退化为相邻主邻居 | ✅ |
| 4 角平均组合（ll1..ll4） | ✅ |
| 实际亮度查询 | ❌ 依赖 Level |

## 3. 行为规格（Spec）

    llxyz  = (trans(z-1) || trans(x-1)) ? diag(x-1,z-1) : ll(x-1)
    llxyZ  = (trans(z+1) || trans(x-1)) ? diag(x-1,z+1) : ll(x-1)
    llXyz  = (trans(z-1) || trans(x+1)) ? diag(x+1,z-1) : ll(x+1)
    llXyZ  = (trans(z+1) || trans(x+1)) ? diag(x+1,z+1) : ll(x+1)
    ll1 = (llxyZ + ll(x-1) + ll(z+1) + center) / 4
    ll4 = (ll(z+1) + center + llXyZ + ll(x+1)) / 4
    ll3 = (center + ll(z-1) + ll(x+1) + llXyz) / 4
    ll2 = (ll(x-1) + llxyz + center + ll(z-1)) / 4

**易错点**：对角条件用 **或**（任一侧透明即采样），不是与；
4 角组合的加数顺序各不相同（ll1 用 x-1 与 z+1，ll2 用 x-1 与 z-1）。

## 4. 映射设计

- AoInputs + ao_corner_lights（复用 corner_or 辅助）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组透明组合（全不透明/全透明/两种混合）；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/ao_sample.json：4 组四角亮度全部一致 |
| 变异测试 | **11/11 捕获**（对角判据、4 处 side/fallback、4 角组合、返回顺序、除数） |
| 关键发现 | 需 `side_a=false, side_b` 不同的用例才能区分 side_b 变异；C++ 数组容量须与项数同步 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 亮度查询 | Level ×9 次 | 输入值 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：方块面网格组装的完整流程。
