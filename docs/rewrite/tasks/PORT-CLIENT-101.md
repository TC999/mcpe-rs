---
id: PORT-CLIENT-101
title: 区块脏标记与距离（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/chunk_dirty.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_chunk_dirty.rs
  - tests/golden/client/chunk_dirty.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-101.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/Chunk.cpp
depends_on: [PORT-CLIENT-016]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-101 · 区块脏标记与距离

## 1. 目标

移植 Chunk 的脏标记三态、两种平方距离、重建图层分发决策。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| setDirty / setClean / isDirty | ✅ |
| distanceToSqr：`dx²+dy²+dz²` | ✅ |
| squishedDistanceToSqr：**y 差值乘 2** 后平方 | ✅ |
| 图层分发：`>` → NextLayer、`==` → Tesselate、`<` → Skip | ✅ |
| 实际顶点生成与 VBO 上传 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    dirty: false 初始；setDirty → true；setClean → false
    distanceToSqr = dx² + dy² + dz²（dx = player.x - chunk.x）
    squishedDistanceToSqr = dx² + (dy·2)² + dz²
    layer_action(tileLayer, currentLayer)：tileLayer > current → NextLayer；== → Tesselate；< → Skip

**易错点**：`squished` 版本把 **y 差值乘 2 再平方**（等价于 y² 乘 4），
用于区块排序时压低垂直距离的权重；距离是 (player - chunk) 而非反向（平方后等价，但保留原式）。

## 4. 映射设计

- ChunkDirty + distance_to_sqr/squished_distance_to_sqr + LayerAction/layer_action
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：3 组脏标记 + 3 组距离对 + 6 组图层分发；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/chunk_dirty.json：12 组脏标记/距离/分发全部一致 |
| 变异测试 | **9/9 捕获**（三个脏标记方法、距离 y/z、squished 两处、两处图层判据） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| VBO/显示列表 | GL 调用 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：Chunk 的 empty 标记与 compiled 状态联动。
