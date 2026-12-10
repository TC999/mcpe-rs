---
id: PORT-CLIENT-080
title: 方块形状分发（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/tesselate_kind.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_tesselate_kind.rs
  - tests/golden/client/tesselate_kind.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-080.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-079]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-080 · 方块形状分发

## 1. 目标

移植 tesselateInWorld 的形状分发：12 种渲染形状映射到对应 tesselation 分支。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| BLOCK/WATER/CACTUS/CROSS/STEM/ROWS | ✅ |
| TORCH/LADDER/DOOR/STAIRS/FENCE/FENCE_GATE | ✅ |
| 其他形状 → None（源中注释掉的 FIRE/RAIL/LEVER/BED 等） | ✅ |
| 实际几何生成 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    0→Block、4→Water、13→Cactus、1→Cross、19→Stem、6→Row、
    2→Torch、8→Ladder、7→Door、10→Stairs、11→Fence、21→FenceGate，其余 None

**易错点**：源中 SHAPE_FIRE(3)、SHAPE_RAIL(9)、SHAPE_LEVER(12)、SHAPE_BED(14)、
SHAPE_RED_DUST(5)、SHAPE_IRON_FENCE(18) 的 tesselation 被注释掉，落到 None。

## 4. 映射设计

- `TesselateKind` 枚举 + `tesselate_kind`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：14 组形状（12 有效 + 2 兜底）；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/tesselate_kind.json：14 组形状分发全部一致 |
| 变异测试 | **12/12 捕获**（11 个分支互换 + None 兜底） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 几何函数 | 各 tesselate* | 枚举标签 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：各形状的顶点生成（Cross/Stem/Torch 等）。
