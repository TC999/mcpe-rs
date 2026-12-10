---
id: PORT-CLIENT-108
title: 箱子渲染（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/chest_render.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_chest_render.rs
  - tests/golden/client/chest_render.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-108.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/tileentity/ChestRenderer.cpp
depends_on: [PORT-CLIENT-107]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-108 · 箱子渲染

## 1. 目标

移植 ChestRenderer 的朝向旋转、双箱平移、开合插值与盖子角曲线。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| data → 旋转：2→180、3→0、4→90、5→-90、其他→0 | ✅ |
| 双箱平移：data==2 且东侧有箱 → (1,0,0)；data==5 且南侧 → (0,0,-1) | ✅ |
| 开合插值 + 与 n/w 邻居取 max | ✅ |
| 盖子角：`o=1-open; o=1-o³; xRot=-o·π/2` | ✅ |
| ChestModel 顶点渲染 | ❌ 依赖模型层 |

## 3. 行为规格（Spec）

    rot：data==2→180、3→0、4→90、5→-90、其它→0
    extraTranslate：data==2 && hasEast → (1,0,0)；data==5 && hasSouth → (0,0,-1)；否则 (0,0,0)
    openness = oOpenness + (openness-oOpenness)·a；再与 n、w 的插值取 max
    lid：o = 1-open；o = 1 - o³；xRot = -(o·π/2)

**易错点**：盖子角不是线性的——先 `1-open` 反转，再取三次方补正（`1-o³`），使小开度时盖子移动缓慢；
双箱平移只对 data==2（配合东侧）与 data==5（配合南侧）生效。

## 4. 映射设计

- chest_rotation / chest_extra_translate / chest_openness / chest_lid_angle
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 朝向 + 4 平移 + 4 开合 + 3 盖子角；
2. 变异测试：≥10 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/chest_render.json：17 组旋转/平移/开合/盖子角全部一致 |
| 变异测试 | **13/13 捕获**（4 旋转、4 平移判据、插值漏 old、邻居取 min、盖子三处） |
| 关键发现 | 「插值漏 old」需 `oOpenness != 0` 的用例才能区分（oop=0 时两式等价） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| ChestModel 顶点 | 模型层 | 未实现 | 依赖模型层 |

## 8. 开放问题

- **OPEN-Q-1**：大箱（largeChest）模型的启用条件（源码中已注释）。
