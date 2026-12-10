---
id: PORT-CLIENT-085
title: 门板面亮度与纹理翻转（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/door_render.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_door_render.rs
  - tests/golden/client/door_render.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-085.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-084]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-085 · 门板面亮度与纹理翻转

## 1. 目标

移植 tesselateDoorInWorld 的三档亮度优先级与负纹理翻转。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 亮度：邻居 → partial 取中心 → lightEmission>0 取 1.0 | ✅ |
| 纹理：tex<0 → -tex 且置翻转标志 | ✅ |
| 门板顶点与 UV | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    br = neighbor；若 partial（yy0>0 / yy1<1 / zz0>0 / zz1<1）则 br = center；
    若 lightEmission > 0 则 br = 1.0（最高优先级）
    tex < 0 → (-tex, flip=true)

**易错点**：三个条件的**优先级**——发光覆盖在 partial 之上；
纹理翻转只在 tex<0 时触发（tex==0 不翻转）。

## 4. 映射设计

- FaceBrightness + door_face_brightness；door_face_texture
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组亮度组合 + 4 组纹理；
2. 变异测试：≥5 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/door_render.json：亮度 6 + 纹理 4 全部一致 |
| 变异测试 | 6/6 捕获（partial 判据、发光阈值、发光值、初始值、翻转判据、翻转符号） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 顶点/UV | Tesselator | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：Stairs/Fence/FenceGate 的几何。
