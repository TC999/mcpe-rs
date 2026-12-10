---
id: PORT-CLIENT-084
title: 梯子朝向几何（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/ladder_geom.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_ladder_geom.rs
  - tests/golden/client/ladder_geom.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-084.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-083]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-084 · 梯子朝向几何

## 1. 目标

移植 tesselateLadderInWorld 的 4 个朝向分支：贴墙顶点坐标。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| face 5（+X）、4（-X）、3（+Z）、2（-Z）四支各 4 顶点 | ✅ |
| r=0.05 贴墙厚度、o=0 偏移 | ✅ |
| 非法朝向 → None | ✅ |
| UV 与顶点写入 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    face 5：(x+r, y+1, z+1) (x+r, y, z+1) (x+r, y, z) (x+r, y+1, z)
    face 4：(x+1-r, y, z+1) (x+1-r, y+1, z+1) (x+1-r, y+1, z) (x+1-r, y, z)
    face 3：(x+1, y, z+r) (x+1, y+1, z+r) (x, y+1, z+r) (x, y, z+r)
    face 2：(x+1, y+1, z+1-r) (x, y+1, z+1-r) (x, y, z+1-r) (x+1, y, z+1-r)

**易错点**：4 个朝向的**顶点顺序各不相同**（缠绕方向不同以保证法线朝外）；
±X 面用 r 偏移、±Z 面用 r 偏移在另一轴；face 4/3/2 的起点与方向各不相同。

## 4. 映射设计

- `LADDER_R` + `ladder_quad(face, x, y, z) -> Option<[顶点;4]>`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 个朝向 + 2 个非法朝向；
2. 变异测试：≥5 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/ladder_geom.json：4 朝向顶点全部一致 |
| 变异测试 | **7/7 捕获**（r 常量、face5 两处、face4、face3、face2、非法兜底） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| UV/顶点流 | Tesselator | 坐标数组 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：Door/Stairs/Fence 的几何。
