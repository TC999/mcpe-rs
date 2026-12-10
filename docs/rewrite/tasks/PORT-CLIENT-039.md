---
id: PORT-CLIENT-039
title: 分块剔除调度与实体渲染过滤（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/level_cull.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_level_cull.rs
  - tests/golden/client/level_cull.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-039.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-CLIENT-038, PORT-RENDER-005]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-039 · 分块剔除调度与实体渲染过滤

## 1. 目标

移植 `LevelRenderer::cull` 的 `(i+cullStep)&15` 分块错开剔除调度，与 `renderEntities` 的
实体过滤（shouldRender + isVisible + 第一人称跳过 + hasChunkAt）及渲染优先级排序。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `cull`：`(i+cullStep)&15` 分块错开、`chunks[i]->cull` 可见计数 | ✅ |
| `hasChunkAt`：y 越界、`x>>4`/`z>>4` 分块地图查询 | ✅ |
| `renderEntities`：shouldRender+isVisible 过滤、第一人称玩家跳过、hasChunkAt、排序 | ✅ |
| 实际 GL 渲染、TileEntity/EntityRenderDispatcher | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    cull：for i in 0..n，若 !empty[i] && (!visible[i] || ((i+cullStep)&15)==0) 则剔除计数 +1
    hasChunkAt：y<0 || y>=128 → false；否则 hasChunk(x>>4, z>>4)（地图查询）
    renderEntities：先 shouldRender(cam) && culler->isVisible(bb)；
      再跳过相机玩家（非第三人称 且 是玩家 且 未睡觉）；再 hasChunkAt(floor(x),floor(y),floor(z))；
      最后按 entityRendererId 升序排序

**易错点**：错开条件是 `(i+cullStep)&15 == 0`（**16 取模**）；相机玩家的跳过顺序在 hasChunkAt 之前；
距离用**到相机**的距离平方（不是到原点）。

## 4. 映射设计

- `EntityView` + `cull_chunks` + `has_chunk_at` + `select_render_entities` + `render_sort`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：分块 3 步 + hasChunk 5 项 + 3 组渲染过滤排序；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/level_cull.json`：分块调度、hasChunk 边界、三组过滤排序全部一致 |
| 变异测试 | **8/8 捕获**（错开掩码、empty 排除、y 上限、第一人称条件、shouldRender 剔除、hasChunk 剔除、排序方向、可见标志），`build/mutate_level_cull.py` |
| 关键发现 | 「shouldRender 剔除」需 **shouldRender=false 且 hasChunk=true** 的实体（如小 box 高 y=127）；初始用 y=64 时距离 3116<4096 反而可见，是等价变异；生成器先写错不跳第一人称，被对拍纠正 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| GL/渲染调度 | 真实执行 | 计数/过滤结果 | 后端未接线 |
| 相机位置插值 | `xOld+(x-xOld)*a` | 直接传位置 | 静态帧插值在本卡无意义 |

## 8. 开放问题

- **OPEN-Q-1**：GL/触摸后端接线与 `Minecraft::render` 装配。
