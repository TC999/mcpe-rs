---
id: PORT-CLIENT-038
title: 实体渲染可见性：距离-尺寸剔除判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_visibility.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_entity_visibility.rs
  - tests/golden/client/entity_visibility.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-038.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/entity/Entity.cpp
  - cpp/handheld/src/world/phys/AABB.h
depends_on: [PORT-CLIENT-037, PORT-RENDER-005]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-038 · 实体渲染可见性

## 1. 目标

移植 `Entity::shouldRender` / `shouldRenderAtSqrDistance` 与 `AABB::getSize`：
实体距相机的距离平方与尺寸缩放后的剔除判定。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `AABB::getSize`：三轴跨度均值 `(xs+ys+zs)/3` | ✅ |
| `shouldRender`：距离平方后转交 `shouldRenderAtSqrDistance` | ✅ |
| `shouldRenderAtSqrDistance`：`size = bb.getSize()*64*viewScale`；`distance < size²` | ✅ |
| `viewScale` 缩放、越界 `<` 语义 | ✅ |
| 视锥剔除 `culler->isVisible`、实体实际渲染 | ❌ 已由 PORT-RENDER-005/后端覆盖 |

## 3. 行为规格（Spec）

    getSize = (x1-x0 + y1-y0 + z1-z0) / 3
    shouldRender(cam)：xd=x-cam.x 等；distance = xd²+yd²+zd²；转 shouldRenderAtSqrDistance(distance)
    shouldRenderAtSqrDistance：size = getSize()*64.0*viewScale；return distance < size*size

**易错点**：距离取**平方**（不开方）；阈值 = (getSize*64*viewScale)²；比较是严格 `<`（等于阈值不可见）；
`getSize` 用直接差（反向 box 得到负尺寸）。

## 4. 映射设计

- `Aabb`（六平面）+ `should_render` + `should_render_at_sqr_distance`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：getSize 3 组 + 距离 5 组 + viewScale 2 组 + 点状 2 组 + 边界；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/entity_visibility.json`：getSize、距离、viewScale、点状、边界全部一致 |
| 变异测试 | **6/6 捕获**（getSize 除 2、反向差、距离平方、64 系数、viewScale、`<` 边界），`build/mutate_entity_visibility.py` |
| 关键发现 | getSize 的 `abs` 变异需**反向 AABB**（x1<x0）才可区分——正向 box 直接差与 abs 相同；`x-cam` 平方反向是等价变异（符号被平方消去）已剔除 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 视锥剔除/实体渲染 | `culler` + GL | 未实现 | PORT-RENDER-005 与后端覆盖 |

## 8. 开放问题

- **OPEN-Q-1**：GL/触摸后端接线与 `Minecraft::render` 装配。
