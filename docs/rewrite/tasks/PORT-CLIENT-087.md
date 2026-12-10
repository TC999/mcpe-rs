---
id: PORT-CLIENT-087
title: 栅栏连接与包围盒（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/fence_tile.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_fence_tile.rs
  - tests/golden/client/fence_tile.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-087.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/FenceTile.h
depends_on: [PORT-CLIENT-086]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-087 · 栅栏连接与包围盒

## 1. 目标

移植 FenceTile 的 connectsTo 判定与 getAABB/updateShape 包围盒调整。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| connectsTo：同 id / 栅栏门 / 实体立方非植物 | ✅ |
| 4 向连接 → 包围盒扩到 0 或 1（默认 6/16..10/16） | ✅ |
| updateShape 高度 1.0、getAABB 高度 1.5 | ✅ |
| 顶点生成 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    connectsTo：tile==id 或 tile==fenceGate → true；
      否则若 solidBlocking && cubeShaped → (material != vegetable)；否则 false
    shape：west/north 默认 6/16、east/south 默认 10/16；连接北→north=0、南→south=1、西→west=0、东→east=1
    AABB 高度 1.5（碰撞/拾取），updateShape 高度 1.0（渲染形状）

**易错点**：`vegetable` 材质的实体方块**不连接**（如南瓜）——
这是「实体但非木/石」的例外；AABB(1.5) 与 shape(1.0) 高度不同。

## 4. 映射设计

- NeighborTile + connects_to + FenceLinks + fence_shape / fence_aabb
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组 connectsTo + 3 组 shape + 3 组 AABB；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/fence_tile.json：连接 6 + 形状 3 + AABB 3 全部一致 |
| 变异测试 | **13/13 捕获**（2 个 id 判据、实体/植物判据、4 个默认值、4 个连接值、AABB 高度） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| Level 查询 | 全局 tiles[] | 结构体输入 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：FenceGate 的开合几何与栅栏顶点渲染。
