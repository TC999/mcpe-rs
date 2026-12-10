---
id: PORT-CLIENT-079
title: 方块渲染形状白名单（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/render_shape.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_render_shape.rs
  - tests/golden/client/render_shape.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-079.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
  - cpp/handheld/src/world/level/tile/Tile.h
depends_on: [PORT-CLIENT-078]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-079 · 方块渲染形状白名单

## 1. 目标

移植 TileRenderer::canRender 的 5 种可 3D 渲染形状，并组合出 3D 手持判定。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| SHAPE 常量全集（-1..21 共 20 个） | ✅ |
| canRender：BLOCK(0)/CACTUS(13)/STAIRS(10)/FENCE(11)/FENCE_GATE(21) | ✅ |
| 组合 held_item_uses_3d：`id<256 && canRender` | ✅ |
| 实际方块几何生成 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    canRender(shape)：shape ∈ {0, 13, 10, 11, 21} → true，其余 false
    held3d：itemId < 256 && canRender(shape)

**易错点**：CROSS_TEXTURE(1)、WATER(4)、FIRE(3)、DOOR(7)、IRON_FENCE(18)、STEM(19) **不在**白名单；
`id < 256` 边界（256 走 flat）。

## 4. 映射设计

- SHAPE_* 常量 + `can_render_shape` + `held_item_uses_3d`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：13 组 shape + 5 组组合；
2. 变异测试：≥5 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/render_shape.json：13 组 shape + 5 组组合全部一致 |
| 变异测试 | **7/7 捕获**（5 个 shape 常量、白名单多一项、3D 边界） |
| 关键发现 | `id<256` 边界需 id=256 用例 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 方块几何 | TileRenderer 顶点 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：renderGuiTile 的 GUI 方块渲染路径。
