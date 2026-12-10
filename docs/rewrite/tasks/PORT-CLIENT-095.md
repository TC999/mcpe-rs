---
id: PORT-CLIENT-095
title: 栅栏门顶点分段（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/fence_gate_geom.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_fence_gate_geom.rs
  - tests/golden/client/fence_gate_geom.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-095.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-088]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-095 · 栅栏门顶点分段

## 1. 目标

移植 tesselateFenceGateInWorld 的关闭态分段：2 边柱 + 6 块门板。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 高度常量 h00=6/16、h01=9/16、h10=12/16、h11=15/16、h20=5/16、h21=16/16 | ✅ |
| 边柱：EAST/WEST 沿 z，否则沿 x | ✅ |
| 关闭态 6 块门板（按方向分两套） | ✅ |
| 打开态分段 | ❌ 后续卡 |

## 3. 行为规格（Spec）

    边柱（EAST/WEST）：(7/16, h20, 0, 9/16, h21, 2/16) 与 (7/16, h20, 14/16, 9/16, h21, 16/16)
    边柱（其他）：(0, h20, 7/16, 2/16, h21, 9/16) 与 (14/16, h20, 7/16, 16/16, h21, 9/16)
    门板（EAST/WEST）：6 段沿 z 分布，其中两段用 h01（矮板）其余用 h11（高板）+ h10 上段
    门板（其他）：6 段沿 x 分布，结构对称

**易错点**：门板是 **6 段拼合**（不是一整块）——两段矮板 (h00..h01) + 两段高板 (h00..h11) + 两段上段 (h10..h11)；
边柱高度用 h20..h21（5/16..16/16），门板用 h00..h11。

## 4. 映射设计

- 高度常量 + `fence_gate_closed_segments(direction)`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：EAST / NORTH / WEST 三种方向；
2. 变异测试：≥10 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/fence_gate_geom.json：3 方向共 24 段全部一致 |
| 变异测试 | **14/14 捕获**（6 个高度常量、边柱判据、边柱 2 处、门板 2 处、else 2 处、少推一段） |
| 关键发现 | `with_capacity(8)` 只预分配、不影响 len，属等价变异；须改为删段才能观测；边柱判据需 WEST 用例 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 打开态 | 另行分段 | 未实现 | 后续卡 |

## 8. 开放问题

- **OPEN-Q-1**：栅栏门打开态的 4 方向分段。
