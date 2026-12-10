---
id: PORT-CLIENT-072
title: 液体亮度（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/liquid_brightness.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_liquid_brightness.rs
  - tests/golden/client/liquid_brightness.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-072.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/LiquidTile.h
depends_on: [PORT-CLIENT-071]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-072 · 液体亮度

## 1. 目标

移植 LiquidTile::getBrightness：取本站与上方亮度的较大值。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 取 max(here, above) | ✅ |
| 亮度查询 | ❌ 依赖 Level 未移植 |

## 3. 行为规格（Spec）

    here > above ? here : above

**易错点**：相等时返回 above（不影响结果）；液体亮度取上下较大值以便水面不漏光。

## 4. 映射设计

- `liquid_brightness`（here, above）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组亮度对；
2. 变异测试：≥1 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/liquid_brightness.json：4 组亮度对全部一致 |
| 变异测试 | 2/2 捕获（取小值、取本站） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 亮度查询 | Level 调用 | 参数输入 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：光照计算与天空光衰减。
