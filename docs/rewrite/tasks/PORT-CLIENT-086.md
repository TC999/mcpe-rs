---
id: PORT-CLIENT-086
title: 楼梯台阶形状（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/stairs_shape.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_stairs_shape.rs
  - tests/golden/client/stairs_shape.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-086.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/StairTile.cpp
depends_on: [PORT-CLIENT-085]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-086 · 楼梯台阶形状

## 1. 目标

移植 StairTile::setStepShape：4 方向分支、倒置位、相邻楼梯转角合并。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 倒置位：bottom/top = (0,0.5) 或 (0.5,1.0) | ✅ |
| 4 方向初始包围盒（EAST/WEST/SOUTH/NORTH） | ✅ |
| 相邻楼梯合并：isStairs + 同倒置 + backDir 匹配 + 未锁定 | ✅ |
| setInnerPieceShape | ❌ 后续卡 |

## 3. 行为规格（Spec）

    dir = data & 3；倒置位 bit4 → (bottom,top)=(0,0.5) 否则 (0.5,1.0)
    EAST: west=0.5,south=1；back=x+1，backDir==NORTH && !lockFront → south=0.5；backDir==SOUTH && !lockBack → north=0.5
    WEST: east=0.5,south=1（条件同上）
    SOUTH: north=0.5,south=1；back=z+1，backDir==WEST && !lockFront → east=0.5；backDir==EAST && !lockBack → west=0.5
    NORTH: 不设初始值（保持 north=0,south=0.5），其余同 SOUTH

**易错点**：DIR_NORTH 分支**不设初始 north/south**；合并需同时满足 isStairs、同倒置位、backDir 匹配、未锁定；
EAST/WEST 的合并调整的是 south/north，SOUTH/NORTH 调整的是 east/west。

## 4. 映射设计

- DIR_/UPSIDEDOWN 常量 + `StepShape` + `stairs_step_shape`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：11 组（4 方向基本 + 4 组合并 + 倒置 + 2 组 lock）；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/stairs_shape.json：11 组形状全部一致 |
| 变异测试 | **11/11 捕获**（3 常量、3 方向初始、merge/翻转判据、合并值、lock 判据、倒置 top） |
| 关键发现 | lock 判据需 backDir==SOUTH 且 lock 为真的用例；C++ 数组大小须同步（否则编译失败） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| isLockAttached | Level 查询 | 布尔输入 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：setInnerPieceShape 与 Fence/FenceGate 几何。
