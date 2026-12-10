---
id: PORT-CLIENT-088
title: 栅栏门开合（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/fence_gate.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_fence_gate.rs
  - tests/golden/client/fence_gate.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-088.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/FenceGateTile.h
  - cpp/handheld/src/world/Direction.h
depends_on: [PORT-CLIENT-087]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-088 · 栅栏门开合

## 1. 目标

移植 FenceGateTile 的开合状态、朝向、AABB 与使用时的方向修正。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| isOpen（bit4）、getDirection（data & 3） | ✅ |
| AABB：开 → None；SOUTH/NORTH → z 向；否则 x 向；高度 1.5 | ✅ |
| player_direction：`((floor(yRot·4/360+0.5)) & 3) % 4` | ✅ |
| use：开→清 bit4；关→方向修正后置 bit4 | ✅ |
| 开关音效/动画 | ❌ 未实现 |

## 3. 行为规格（Spec）

    isOpen = (data & 4) != 0；getDirection = data & 3
    AABB：isOpen → None；data∈{NORTH(2), SOUTH(0)} → z∈[6/16,10/16]；否则 x∈[6/16,10/16]；高度 1.5
    playerDir = ((floor(yRot·4/360 + 0.5)) & 3) % 4
    use：已开 → data & ~4；未开 → 若 current == (dir+2)%4 则 data = dir，然后 data | 4

**易错点**：Direction 常量是 **SOUTH=0, WEST=1, NORTH=2, EAST=3**（与 StairTile 的 DIR_* 编号不同！）；
方向修正条件是 `current == (dir+2)%4`（相反方向才重设）；AABB 高度 1.5。

## 4. 映射设计

- DIRECTION_*/OPEN_BIT + is_open/get_direction + fence_gate_aabb + player_direction + fence_gate_use
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：状态 6 + AABB 4 + 朝向 5 + use 4；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/fence_gate.json：19 组状态/AABB/朝向/use 全部一致 |
| 变异测试 | **12/12 捕获**（2 常量、isOpen、遮罩、3 个 AABB、朝向公式、use 三处） |
| 关键发现 | Direction 与 StairTile 的 DIR_* 编号不同，不能混用 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 音效/动画 | levelEvent | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：栅栏门顶点几何（开合两态）。
