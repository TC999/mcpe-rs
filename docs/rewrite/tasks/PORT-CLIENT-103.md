---
id: PORT-CLIENT-103
title: 区块范围与线性坐标（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/chunk_grid.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_chunk_grid.rs
  - tests/golden/client/chunk_grid.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-103.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
  - cpp/handheld/src/client/renderer/LevelRenderer.h
depends_on: [PORT-CLIENT-102]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-103 · 区块范围与线性坐标

## 1. 目标

移植 LevelRenderer 的区块网格维度计算与线性坐标公式。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| CHUNK_SIZE=16、LEVEL_HEIGHT=128、MAX_DIST=400 | ✅ |
| x/z = `(dist/16)+1`、y = `128/16` | ✅ |
| length = x·y·z | ✅ |
| 线性坐标 `(z·yChunks + y)·xChunks + x` | ✅ |
| 实际 Chunk 对象分配 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    dist = min(dist, 400)
    xChunks = (int)(dist/16) + 1；yChunks = 128/16 = 8；zChunks 同 xChunks
    chunksLength = xChunks · yChunks · zChunks
    getLinearCoord(x,y,z) = (z·yChunks + y)·xChunks + x

**易错点**：x/z 都要 **+1**（视距整除时仍需多一圈边界）；y 轴固定 8 段（128/16）；
线性坐标的乘法顺序是 `(z·y + y)·x + x`（z 最外层、x 最内层）。

## 4. 映射设计

- CHUNK_SIZE/LEVEL_HEIGHT/MAX_DIST + ChunkGrid/chunk_grid + linear_coord
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组视距 + 4 组线性坐标；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/chunk_grid.json：8 组维度/坐标全部一致 |
| 变异测试 | **10/10 捕获**（三常量、上限判据、x/y/z 三处、长度、坐标公式两处） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| RPI 视距 ×0.6 | 平台宏 | 未实现 | 平台待定 |

## 8. 开放问题

- **OPEN-Q-1**：GFX_SMALLER_CHUNKS 变体（CHUNK_SIZE=8）。
