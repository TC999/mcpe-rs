---
id: PORT-CLIENT-110
title: 方块实体渲染调度（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/tile_entity_dispatch.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_tile_entity_dispatch.rs
  - tests/golden/client/tile_entity_dispatch.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-110.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/tileentity/TileEntityRenderDispatcher.cpp
depends_on: [PORT-CLIENT-109]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-110 · 方块实体渲染调度

## 1. 目标

移植 TileEntityRenderDispatcher 的玩家插值准备、64 格距离剔除、偏移后坐标。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| prepare：6 个字段（rotY/rotX/x/y/z）各自插值 | ✅ |
| 距离剔除：平方距离 < 64²（严格小于） | ✅ |
| 渲染坐标：entity - offset | ✅ |
| 渲染器查找与实际绘制 | ❌ 依赖渲染器注册表 |

## 3. 行为规格（Spec）

    prepare：v = old + (new - old)·a（rotY、rotX、x、y、z 共 5 个字段）
    shouldRender：distanceToSqr(entity, cam) < 4096
    renderPos：(e.x - xOff, e.y - yOff, e.z - zOff)

**易错点**：剔除半径是 **64² = 4096** 且判据为**严格小于**（恰好 64 格不渲染）；
渲染坐标要**减去**插值后的相机偏移（不是加）。

## 4. 映射设计

- CameraPrep + prepare + tile_distance_to_sqr + TILE_RENDER_RADIUS_SQR + should_render_tile + tile_render_pos
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：2 组 prepare + 4 组距离/剔除 + 1 组偏移坐标；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/tile_entity_dispatch.json：7 组插值/剔除/坐标全部一致 |
| 变异测试 | **10/10 捕获**（5 个插值字段、距离漏 z、半径、剔除判据、偏移 x/y） |
| 关键发现 | 偏移 y 的变异需 `offset.y != 0` 的用例（减 0 与加 0 等价） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 渲染器注册表 | map<id, renderer> | 未实现 | 依赖各 renderer |

## 8. 开放问题

- **OPEN-Q-1**：方块实体亮度取值（getBrightness 的语义）。
