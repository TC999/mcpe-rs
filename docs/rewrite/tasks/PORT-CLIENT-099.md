---
id: PORT-CLIENT-099
title: 雾色与天空色混合（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/fog_color.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_fog_color.rs
  - tests/golden/client/fog_color.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-099.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
depends_on: [PORT-CLIENT-098]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-099 · 雾色与天空色混合

## 1. 目标

移植 GameRenderer 的雾色计算：whiteness 混合、液体覆盖、亮度插值调制、anaglyph 重算。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `f = fog + (sky - fog) * whiteness` 三通道 | ✅ |
| 水下 (0.02,0.02,0.2)、岩浆下 (0.6,0.1,0.0) | ✅ |
| `brr = fogBrO + (fogBr - fogBrO)*a`，三通道乘 brr | ✅ |
| anaglyph：r=(r·30+g·59+b·11)/100、g=(r·30+g·70)/100、b=(r·30+b·70)/100 | ✅ |
| glClearColor 调用 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    fr = fog.x + (sky.x - fog.x) * whiteness（fg/fb 同理）
    水下 → (0.02, 0.02, 0.2)；岩浆下 → (0.6, 0.1, 0.0)
    brr = fogBrO + (fogBr - fogBrO) * a；三通道乘 brr
    anaglyph → frr=(fr·30+fg·59+fb·11)/100、fgg=(fr·30+fg·70)/100、fbb=(fr·30+fb·70)/100

**易错点**：anaglyph 的 **g 与 b 都用原始 fr**（先算出三个临时量再统一赋值）；
液体覆盖发生在亮度调制**之前**（所以水下的最终色也被 brr 缩放）。

## 4. 映射设计

- LiquidKind + fog_color
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：纯混合 / 全天空+亮度插值 / 水下 / 岩浆 / anaglyph 五组；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/fog_color.json：5 组雾色全部一致 |
| 变异测试 | **11/11 捕获**（混合方向、g/b 漏混合、水下 b、岩浆 g/r、亮度插值、漏调制、3 处 anaglyph 权重） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| glClearColor | GL 调用 | 返回值 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：天空色 getSkyColor 随时间/生物群系变化的部分。
