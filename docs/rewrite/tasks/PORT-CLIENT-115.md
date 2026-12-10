---
id: PORT-CLIENT-115
title: 亮度更新触发（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/light_update.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_light_update.rs
  - tests/golden/client/light_update.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-115.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-CLIENT-114]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-115 · 亮度更新触发

## 1. 目标

移植 updateLightIfOtherThan 的期望亮度推断与触发判定、getBrightness 的越界 surrounding。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 早退：`hasCeiling && layer==Sky`；`!hasChunk` | ✅ |
| Sky：isSkyLit 时 expected 提升到 15 | ✅ |
| Block：lightEmission 更大时提升 expected | ✅ |
| 触发：`current != expected` | ✅ |
| 越界：y<0 或 y>=DEPTH → surrounding（Sky=15/Block=0） | ✅ |
| 实际 BFS 传播 | ❌ 依赖区块存储 |

## 3. 行为规格（Spec）

    if hasCeiling && layer==Sky → Skip；if !hasChunk → Skip
    expected = expectedIn；Sky 且 isSkyLit → 15；Block 且 emission > expected → emission
    if current != expected → Update 否则 Unchanged
    layerBrightness 越界 → surrounding（Sky 15、Block 0）

**易错点**：Sky 的 expected **无条件**被提升为 15（不看 emission）；
只有 Block 层才考虑 lightEmission；越界判定是 `y < 0 || y >= DEPTH`（y=0 合法）。

## 4. 映射设计

- LightLayer（含 surrounding）+ LightAction + update_light_action + layer_brightness_edge
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：8 组触发判定 + 6 组越界；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/light_update.json：8 组判定 + 6 组越界全部一致 |
| 变异测试 | **10/10 捕获**（2 surrounding、天花板、区块、isSkyLit 两处、发光比较、比较符、越界两处） |
| 关键发现 | `y<0` vs `y<=0` 需 y=0 的用例才能区分 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| BFS 队列传播 | Level 光照队列 | 未实现 | 依赖区块存储 |

## 8. 开放问题

- **OPEN-Q-1**：光源 BFS 的衰减与队列优先级。
