---
id: PORT-CLIENT-089
title: 楼梯内角形状（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/stairs_inner.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_stairs_inner.rs
  - tests/golden/client/stairs_inner.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-089.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/StairTile.cpp
depends_on: [PORT-CLIENT-086]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-089 · 楼梯内角形状

## 1. 目标

移植 StairTile::setInnerPieceShape：内角补块的 4 方向分支。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 默认 west=0, east=0.5, north=0.5, south=1.0 | ✅ |
| DIR_EAST/WEST 用 front=x∓1，调整 north/south（WEST 另改 west/east） | ✅ |
| DIR_SOUTH/NORTH 用 front=z∓1，NORTH 不设初始 | ✅ |
| has_inner 才 setShape | ✅ |
| 顶点生成 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    倒置位 → (bottom,top)=(0,0.5) 否则 (0.5,1.0)
    EAST：frontDir==NORTH && !lockFront → (north,south)=(0,0.5)；frontDir==SOUTH && !lockBack → (0.5,1)
    WEST：先设 (west,east)=(0.5,1)，条件同 EAST
    SOUTH：先设 (north,south)=(0,0.5)；frontDir==WEST && !lockFront → 仅 has_inner；frontDir==EAST && !lockBack → (west,east)=(0.5,1)
    NORTH：不设初始，条件同 SOUTH

**易错点**：DIR_SOUTH/NORTH 的 **frontDir==WEST 分支只置 has_inner 而不改坐标**（与 EAST/WEST 的两支都改不同）；
WEST 先无条件设 west/east 再判 frontDir。

## 4. 映射设计

- `InnerShape` + `stairs_inner_shape`（复用 stairs_shape 的 DIR_*/UPSIDEDOWN）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：10 组（4 方向 × 分支 + 倒置 + 锁定）；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/stairs_inner.json：10 组内角形状全部一致 |
| 变异测试 | **9/9 捕获**（EAST 两值、WEST 两处、SOUTH 两处、merge、倒置、lock） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| isLockAttached | Level 查询 | 布尔输入 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：StairTile::clip 的碰撞射线检测（DEAD_SPACES）。
