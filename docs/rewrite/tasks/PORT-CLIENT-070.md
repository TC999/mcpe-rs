---
id: PORT-CLIENT-070
title: 岩浆遇水凝固（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/lava_water.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_lava_water.rs
  - tests/golden/client/lava_water.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-070.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/LiquidTile.h
depends_on: [PORT-CLIENT-069]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-070 · 岩浆遇水凝固

## 1. 目标

移植 LiquidTile::updateLiquid 的岩浆分支：邻水时按 data 转黑曜石/石砖。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 仅岩浆处理 | ✅ |
| 邻水检测（4 水平 + 1 上，不含下方） | ✅ |
| data==0 → 黑曜石(49)；data<=4 → 石砖(108)；>4 无变化 | ✅ |
| 嘶嘶声/粒子 | ❌ 未实现 |

## 3. 行为规格（Spec）

    非岩浆或邻无水 → None；data==0 → obsidian；data<=4 → stoneBrick；data>4 → None

**易错点**：邻水检测**不含下方**（y-1 被注释掉）；data 4 是石砖上界，5 起无变化。

## 4. 映射设计

- `lava_meets_water`（is_lava/has_water/data）-> Option<i32>
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：7 组岩浆/水/data 组合；
2. 变异测试：≥4 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/lava_water.json：7 组凝固判定全部一致 |
| 变异测试 | 6/6 捕获（岩浆/邻水判据、data==0、data<=4、两种 id） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| fizz 音效/粒子 | 副作用 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：水遇岩浆的对称逻辑（水被蒸干）。
