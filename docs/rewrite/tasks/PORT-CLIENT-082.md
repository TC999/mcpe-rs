---
id: PORT-CLIENT-082
title: 方块面亮度分级（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/face_shade.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_face_shade.rs
  - tests/golden/client/face_shade.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-082.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-081]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-082 · 方块面亮度分级

## 1. 目标

移植 tesselateCactusInWorld 等使用的 4 档面亮度系数与着色计算。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 4 档系数：底 0.5、顶 1.0、南北 0.8、东西 0.6 | ✅ |
| 着色 `factor * rgb * brightness` | ✅ |
| 内缩常量 1/16 | ✅ |
| 仙人掌顶点/面剔除 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    face_factor：0→0.5、1→1.0、2/3→0.8、4/5→0.6、其他→1.0
    shade：factor · rgb · brightness（逐分量）
    INSET = 1/16

**易错点**：底面最暗（0.5）、顶面最亮（1.0）；南北(0.8) 比东西(0.6) 亮——
这四档是所有方块面光照的统一约定。

## 4. 映射设计

- FACE_* 常量 + `face_factor` + `shade_face` + `INSET`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 面系数 + 6 面着色 + 内缩；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/face_shade.json：13 组系数/着色/内缩全部一致 |
| 变异测试 | **8/8 捕获**（4 个系数、内缩、2 处面映射、缺亮度） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 仙人掌几何 | Tesselator | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：smooth lighting（顶点 AO）计算。
