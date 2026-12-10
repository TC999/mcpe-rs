---
id: PORT-CLIENT-049
title: 方块碰撞判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/tile_solid.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_tile_solid.rs
  - tests/golden/client/tile_solid.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-049.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-CLIENT-039]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-049 · 方块碰撞判定

## 1. 目标

移植 `Level` 的碰撞判定：`isSolidBlockingTile`、`isSolidRenderTile`、`extinguishFire` 坐标偏移。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `is_solid_blocking_tile`：空 → false；`isSolidBlocking() && isCubeShaped()` | ✅ |
| `is_solid_render_tile`：空 → false；`isSolidRender()` | ✅ |
| `extinguish_offset`：面坐标偏移 | ✅ |
| 方块注册表、碰撞形状 | ❌ 依赖 Tile 未移植 |

## 3. 行为规格（Spec）

    isSolidBlockingTile = tile 非空 && material.isSolidBlocking() && tile.isCubeShaped()
    isSolidRenderTile = tile 非空 && tile.isSolidRender()
    extinguishOffset：face 0/1/2/3/4/5 → (0,∓1,0)/(0,0,∓1)/(∓1,0,0)

**易错点**：空方块先判 false；碰撞判定需**同时** solidBlocking 且 cubeShaped；
面偏移与撞面方向一致（下减 y、北减 z、西减 x）。

## 4. 映射设计

- `is_solid_blocking_tile`/`is_solid_render_tile`/`extinguish_offset`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：碰撞 5 组 + 渲染 1 + 面偏移 6 组；
2. 变异测试：≥5 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/tile_solid.json`：碰撞/渲染判定、面偏移全部一致 |
| 变异测试 | **6/6 捕获**（碰撞判据、空方块、渲染判据、三个面偏移），`build/mutate_tile_solid.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 方块碰撞形状 | 全局表 | 布尔输入 | Tile 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：`Tile::isCubeShaped` 的各方块实现。
