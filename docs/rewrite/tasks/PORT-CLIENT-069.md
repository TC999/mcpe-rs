---
id: PORT-CLIENT-069
title: 液体面剔除覆盖（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/liquid_face_cull.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_liquid_face_cull.rs
  - tests/golden/client/liquid_face_cull.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-069.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/LiquidTile.h
depends_on: [PORT-CLIENT-068]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-069 · 液体面剔除覆盖

## 1. 目标

移植 `LiquidTile::shouldRenderFace`：同材质/冰面剔除、顶面强制渲染、其余走基类。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 相邻同材质 → false | ✅ |
| 相邻冰 → false | ✅ |
| face 1 → true（顶面强制） | ✅ |
| 其余走 `Tile::shouldRenderFace` | ✅（复用 PORT-CLIENT-068） |
| 材质查询 | ❌ 依赖 Level 未移植 |

## 3. 行为规格（Spec）

    相邻材质相同 → false；冰 → false；face==1 → true；否则调用基类 shouldRenderFace

**易错点**：检查顺序严格（同材质/冰在 face 1 之前）；液体顶面**强制**渲染（face 1 早返回 true）。

## 4. 映射设计

- `NeighborMaterial` + `liquid_should_render_face`（复用 `face_cull::should_render_face`）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：7 组液体面剔除；
2. 变异测试：≥3 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/liquid_face_cull.json：7 组面剔除全部一致 |
| 变异测试 | 4/4 捕获（同材质、冰、face1、基类调用） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 材质查询 | Level 调用 | 枚举输入 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：液体面几何与流动纹理的层渲染。
