---
id: PORT-CLIENT-113
title: 亮度计算（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/light_level.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_light_level.rs
  - tests/golden/client/light_level.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-113.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/Level.cpp
  - cpp/handheld/src/world/level/dimension/Dimension.cpp
depends_on: [PORT-CLIENT-112]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-113 · 亮度计算

## 1. 目标

移植 getRawBrightness 的传播特例与边界钳制、Dimension 的亮度斜坡、isDay。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 传播特例：半砖/耕地取 (上,+X,-X,+Z,-Z) 最大 | ✅ |
| 边界：y<0 → 0；y>=128 → max(0, 15-skyDarken) | ✅ |
| 亮度斜坡 | ✅ |
| isDay：skyDarken < 4 | ✅ |
| 区块光照查询与光源传播 | ❌ 依赖 LevelChunk |

## 3. 行为规格（Spec）

    传播：br = max(上, +X, -X, +Z, -Z)
    y<0 → 0；y>=128 → max(0, 15 - skyDarken)
    brightnessRamp[i] = ((1-v)/(v*3+1))*(1-0.05) + 0.05*3，v = 1 - i/16
    isDay = skyDarken < 4

**易错点**：亮度斜坡的分母是 3v+1（不是 v+1），环境光在末尾乘 3（源码注释称为提升十倍）；
y 上界的钳制发生在减去 skyDarken 之后（可能为负，需钳 0）。

## 4. 映射设计

- DEPTH/MAX_BRIGHTNESS/AMBIENT_LIGHT + brightness_ramp/table + propagate_max + raw_brightness_edge + is_day
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：16 项斜坡 + 5 组传播 + 6 组边界 + 4 组 isDay；
2. 变异测试：≥10 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/light_level.json：16 项斜坡 + 5 传播 + 6 边界 + 4 isDay 全部一致 |
| 变异测试 | **12/12 捕获**（3 常量、斜坡三处、传播两处、边界三处、isDay） |
| 关键发现 | 传播中 xm 需唯一最大值用例；上界钳制需 skyDarken>15 的用例 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 光照传播 | LevelChunk 数组 | 未实现 | 依赖区块存储 |

## 8. 开放问题

- **OPEN-Q-1**：progress 记载光照原版有缺陷、按正确语义——本卡只覆盖可对拍的常量与公式部分，缺陷修正留待光照传播卡。
