---
id: PORT-CLIENT-078
title: flat 物品几何与摆放（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/flat_item.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_flat_item.rs
  - tests/golden/client/flat_item.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-078.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/ItemInHandRenderer.cpp
depends_on: [PORT-CLIENT-077]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-078 · flat 物品几何与摆放

## 1. 目标

移植 renderItem 的 flat 物品几何（前后两面 + 4 边框 16 段）与摆放变换。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 厚度 1/16，前面 (0,0,0)-(r,1,0)，背面 z=-dd | ✅ |
| 4 边框 16 段：p=i/16、左 x=r·p、右 x=r·p+1/16、上 y=r·p+1/16 | ✅ |
| UV：u0+(u1-u0)·p-0.5/256；v1+(v0-v1)·p-0.5/256 | ✅ |
| 摆放：translate(-0,-0.3,0)、scale 1.5、旋转 50°Y / 335°Z、translate(-15/16,-1/16,0) | ✅ |
| Tesselator 顶点写入 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    前面：(0,0,0),(r,0,0),(r,1,0),(0,1,0)；背面 z=-1/16，顺序 (0,1),(r,1),(r,0),(0,0)
    边框：i∈[0,16)、p=i/16；左 x=r·p、右 x=r·p+1/16；上 y=r·p+1/16
    UV 减量统一 -0.5/256（防纹理渗色）
    摆放：xo=0、yo=0.3、s=1.5、50°Y、45+290°Z、(-15/16, -1/16, 0)

**易错点**：背面顶点顺序与前面不同；UV 减量是 0.5/256（不是 0.25）；
Z 旋转是 45+290=335 度；平移 -15/16（不是 -1）。

## 4. 映射设计

- `flat_item_faces` + `border_*` 系列 + `FlatPlacement`/`flat_placement`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：前后 8 顶点 + 边框 2 段 + 摆放 1 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/flat_item.json：几何/边框/摆放全部一致 |
| 变异测试 | **10/10 捕获**（厚度、背面 z、段数、右边界、两种 UV、scale、两旋转、平移） |
| 关键发现 | 初版 border_p 硬编码 16 不读常量，段数变异漏检；改读常量后捕获 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| Tesselator 写入 | 顶点流 | 参数化输出 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：3D 方块手持渲染（tileRenderer 路径）。
