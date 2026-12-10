---
id: PORT-CLIENT-090
title: 楼梯碰撞射线选择（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/stairs_clip.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_stairs_clip.rs
  - tests/golden/client/stairs_clip.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-090.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/StairTile.cpp
depends_on: [PORT-CLIENT-089]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-090 · 楼梯碰撞射线选择

## 1. 目标

移植 StairTile::clip 的 DEAD_SPACES 索引与最近命中选择。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| DEAD_SPACES[8][2] 表 | ✅ |
| 索引 `dir + (upsideDown ? 4 : 0)` | ✅ |
| 屏蔽两个 dead 索引后选 `dist > closestDist` 的最大者 | ✅ |
| 实际 8 次 ray-AABB 求交 | ❌ 依赖 AABB 与 Level |

## 3. 行为规格（Spec）

    DEAD_SPACES = [[2,6],[3,7],[2,3],[6,7],[0,4],[1,5],[0,1],[4,5]]
    idx = (data & 3) + (upsideDown ? 4 : 0)
    select：closestDist 初值 0，跳过 dead 两个索引，dist > closestDist 才更新（取最大，且必须 > 0）

**易错点**：选的是距离 **b** 平方距离的**最大**者（不是最小）；
初始 closestDist = 0 意味着 dist 必须严格 > 0 才会被选中。

## 4. 映射设计

- `DEAD_SPACES` 常量 + `dead_spaces(data)` + `select_clip(hits, dead)`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：8 组 dead 索引 + 4 组选择；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/stairs_clip.json：8 组索引 + 4 组选择全部一致 |
| 变异测试 | **9/9 捕获**（4 个表项、索引翻转、dir 掩码、未屏蔽、选最小、初始距离） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 8 次 ray-AABB | super::clip | 命中/距离输入 | Level/AABB 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：8 个子盒的 ray-AABB 求交本身。
