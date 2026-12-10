---
id: PORT-CLIENT-096
title: 栅栏门打开态分段（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/fence_gate_open.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_fence_gate_open.rs
  - tests/golden/client/fence_gate_open.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-096.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-095]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-096 · 栅栏门打开态分段

## 1. 目标

移植 tesselateFenceGateInWorld 的打开态：4 个方向各 2 边柱 + 6 段门板。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 边柱与关闭态相同（2 段） | ✅ |
| EAST：x0=9/16、x1=13/16、x2=15/16；z 用 0/2/14/16 | ✅ |
| WEST：x0=1/16、x1=3/16、x2=7/16 | ✅ |
| SOUTH：z0=9/16、z1=13/16、z2=15/16 | ✅ |
| NORTH：z0=1/16、z1=3/16、z2=7/16 | ✅ |
| 顶点流写入 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    边柱：EAST/WEST 沿 z 两端；其它沿 x 两端
    EAST：6 段 x 分 [9,13] 与 [13,15]，z 用 [0,2] 与 [14,16]；高板 h00..h11、矮板 h00..h01、上段 h10..h11
    WEST：x 分 [1,3] 与 [3,7]（顺序与 EAST 相反）
    SOUTH：x 两端 [0,2]/[14,16]，z 用 [9,13] 与 [13,15]
    NORTH：z 用 [1,3] 与 [3,7]

**易错点**：4 个方向的**坐标系与分段顺序各不相同**（EAST 是 x 向外、WEST 相反）；
打开态门板朝外侧伸出，因此坐标范围在方块边界附近（如 9..15/16）。

## 4. 映射设计

- `fence_gate_open_segments(direction)`（复用 fence_gate_geom 的 H* 常量与 Shape6）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：EAST/WEST/SOUTH/NORTH 四方向各 8 段；
2. 变异测试：≥10 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/fence_gate_open.json：4 方向共 32 段全部一致 |
| 变异测试 | **14/14 捕获**（9 个坐标常量、4 段高度/顺序、少推一段） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 顶点流 | Tesselator | 段列表 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：床（BedTile）与铁轨的几何。
