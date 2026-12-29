---
id: PORT-CLIENT-128
title: 实体剔除/排序接线：shouldRender + 视锥 + hasChunkAt → render_sort
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_batch.rs
  - crates/mc-client/tests/entity_batch.rs
  - docs/rewrite/tasks/PORT-CLIENT-128.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
  - cpp/handheld/src/world/entity/Entity.cpp
  - cpp/handheld/src/world/entity/EntityRendererId.h
depends_on: [PORT-CLIENT-127, PORT-CLIENT-039, PORT-RENDER-012]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-128 · 实体剔除/排序接线

## 1. 目标

把 `LevelRenderer::renderEntities` 的过滤与排序（`level_cull` 已有 L0 纯逻辑）
接进 `build_mob_batches`：按源顺序 `shouldRender → culler.isVisible → 第一人称跳过 →
hasChunkAt → render_sort(rendererId 升序)` 选取要渲染的 mob，避免全量烘焙。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `shouldRender`（距离-尺寸判定） | ✅ |
| 视锥剔除（`FrustumCuller::is_visible`） | ✅ |
| `hasChunkAt`（实体所在区块已加载） | ✅ |
| `render_sort`（按 `rendererId` 升序） | ✅ |
| `noEntityRenderFrames` 抑制 | ❌ 窗口无此机制（未建模） |
| 第一人称相机玩家跳过 | ❌ mob 表不含玩家 |

## 3. 行为规格（Spec）

    build_mob_batches(level, cam, frustum, a):
      views[i] = cull_view(mob[i])          # 带 bb / view_scale / renderer_id
      sel = select_render_entities(views, cam.x, cam.y, cam.z, visible_all=true,
            third_person=true, camera_player_idx=None, chunk_map, map_width)
      render_sort(views, sel)
      for i in sel: bake(view[i]) → 按纹理分组

**易错点**：
- `chunk_map` 来自 `level.has_chunk(cx, cz)`（`has_chunk_at` 内部再查 y 范围）；
- 视锥用 `FrustumCuller`（源 `culler->isVisible(bb)`）；
- `select_render_entities` 的 `visible` 数组全为 true（源 `shouldRender && culler.isVisible` 已合并到函数内）；
- `should_render` 用**插值后**坐标，`bb`/`view_scale` 取实体当前值。

## 4. 映射设计

- `entity_batch` 新增 `cull_view(mob) -> level_cull::EntityView` 与 `cull_filter(level, views, cam) -> Vec<usize>`；
- `build_mob_batches` 改用剔除后的下标顺序烘焙；
- 相机来源：`PlayApp::entity_batches` 已有 `self.camera()`；视锥由 `mvp`（proj×view）算得 `Frustum::calculate` + `FrustumCuller`；
- 新增依赖：无；unsafe：无。

## 5. 验收标准

1. 远处生物（超过 `shouldRender` 距离平方）被剔除；
2. 视锥外的生物被剔除；
3. 未加载区块里的生物被剔除；
4. 同类生物按 `renderer_id` 排序后烘焙（批次纹理顺序稳定）；
5. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-client/tests/entity_batch.rs` **8/8**（新增 3 项）：远处实体（`shouldRender` 距离-尺寸）被剔除；未加载区块（`hasChunkAt`）被剔除；identity 视锥外实体被 `FrustumCuller` 剔除；原有 5 项在补区块后全绿 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（264 套全绿）、`python tools/golden/verify.py`（files=204）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `noEntityRenderFrames` | 冻结/切换时抑制一帧 | 不建模 | 窗口无该状态机 |
| 玩家实体 | `PlayerRenderer` | mob 表不含玩家 | 玩家第一人称应跳过（127） |

## 8. 开放问题

- **OPEN-Q-1**：`view_scale` 的 `Entity::getViewScale`（玩家 0.9、其余 1.0）在本卡恒 1.0；若有非玩家缩放生物需补。
