---
id: PORT-CLIENT-068
title: 方块面剔除判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/face_cull.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_face_cull.rs
  - tests/golden/client/face_cull.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-068.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/Tile.cpp
depends_on: [PORT-CLIENT-049]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-068 · 方块面剔除判定

## 1. 目标

移植 `Tile::shouldRenderFace`：世界边界、形状偏移、相邻方块渲染判定、雪面覆盖。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 世界边界（y=-1、x=-1、x=256、z=-1、z=256） | ✅ |
| 形状偏移（yy0>0、yy1<1 等 → true） | ✅ |
| 相邻空 → true；相邻雪 face 1 → false；否则 !isSolidRender | ✅ |
| 实际方块表查询 | ❌ 依赖 Tile 未移植 |

## 3. 行为规格（Spec）

    世界底/边界先返回 false；形状偏移（6 个方向）返回 true；
    相邻空 → true；face 1 且相邻是顶雪 → false；否则 !isSolidRender()

**易错点**：检查顺序严格（边界 → 形状 → 相邻）；顶雪只遮挡顶面（face 1）。

## 4. 映射设计

- `FaceQuery` + `should_render_face`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：7 组面剔除（空/实心/雪/世界底/形状偏移/xx1<1/x=-1）；
2. 变异测试：≥4 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/face_cull.json：7 组面剔除全部一致 |
| 变异测试 | 6/6 捕获（世界底、形状偏移、空相邻、雪面、solidRender、x=-1） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 方块表查询 | 全局 tiles[] | 布尔输入 | Tile 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：各子类 shouldRenderFace 覆盖（半砖/楼梯/液体）。
