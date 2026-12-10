---
id: PORT-CLIENT-092
title: 环境光遮蔽四角颜色（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/ao_colors.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_ao_colors.rs
  - tests/golden/client/ao_colors.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-092.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-091]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-092 · 环境光遮蔽四角颜色

## 1. 目标

移植 blsmooth 分支的四角亮度平均与 tint×面系数着色。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 4 角平均 `(a+b+c+d)/4` | ✅ |
| 非平滑分支四角同值 | ✅ |
| 着色 `c = base × faceFactor × llN`（base = tint 或 1.0） | ✅ |
| 8 邻居亮度采样与偏移映射 | ❌ 依赖 Level |

## 3. 行为规格（Spec）

    ll = (a + b + c + d) / 4
    base = tint ? (tr,tg,tb) : (1,1,1)
    cN.channel = base.channel × faceFactor × ll[N]
    非平滑：ll1=ll2=ll3=ll4=ll0y0

**易错点**：tint 为 None 时 base 是 **1.0**（不是 0）；
三通道各自的 base 不同（tint 的 r/g/b），面系数与 ll 对三通道相同。

## 4. 映射设计

- `avg4` + `flat_ll` + `AoColors` + `ao_colors`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：3 组平均 + 无 tint + 带 tint + 非平滑；
2. 变异测试：≥5 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/ao_colors.json：6 组平均/着色/非平滑全部一致 |
| 变异测试 | **8/8 捕获**（除数、漏项、flat、tint 默认、三通道各漏一项、循环越界） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 邻居亮度采样 | Level 查询 ×8 | ll 数组输入 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：8 邻居亮度的偏移映射（llxyZ 等命名解码）。
