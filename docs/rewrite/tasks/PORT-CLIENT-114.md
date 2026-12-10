---
id: PORT-CLIENT-114
title: 区块原始亮度（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/chunk_light.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_chunk_light.rs
  - tests/golden/client/chunk_light.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-114.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/chunk/LevelChunk.cpp
depends_on: [PORT-CLIENT-113]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-114 · 区块原始亮度

## 1. 目标

移植 LevelChunk::getRawBrightness：天空光减阻尼后与方块光取大，并记录 touchedSky 副作用。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| light = skyLight - skyDampen | ✅ |
| 若 blockLight > light 则用之 | ✅ |
| touchedSky = 减阻尼前 skyLight > 0 | ✅ |
| isSkyLit：sky>=15 或 y>=128 | ✅ |
| 天空光/方块光数组存储 | ❌ 依赖区块存储 |

## 3. 行为规格（Spec）

    light = skyLight；touchedSky = (light > 0)
    light -= skyDampen
    if blockLight > light then light = blockLight
    isSkyLit = skyLight >= 15 || y >= 128

**易错点**：touchedSky 取的是**减阻尼之前**的 skyLight（顺序敏感）；
结果**不钳制负值**——但方块光为 0 时 `0 > -3` 成立，所以负数实际被 0 覆盖；
若方块光数组返回负值才可能外泄（源中不会）。

## 4. 映射设计

- RawBrightness + raw_brightness + is_sky_lit
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组原始亮度 + 4 组 isSkyLit；
2. 变异测试：≥7 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/chunk_light.json：10 组亮度/天空判定全部一致 |
| 变异测试 | **9/9 捕获**（touchedSky 两处、阻尼两处、方块光两处、isSkyLit 三处） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录 |

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 光照数组 | NibbleArray | 未实现 | 依赖区块存储 |

## 8. 开放问题

- **OPEN-Q-1**：光源传播（updateLight）的 BFS 队列与衰减。
