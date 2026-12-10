---
id: PORT-CLIENT-081
title: 十字植物几何（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/cross_plant.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_cross_plant.rs
  - tests/golden/client/cross_plant.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-081.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-080]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-081 · 十字植物几何

## 1. 目标

移植 tesselateCrossInWorld 的颜色分解与高草种子抖动。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 颜色分解 `(col>>16)&0xff / 255` 等三通道 | ✅ |
| 高草种子 `(x·3129871) ^ (z·116129781) ^ y`，再 `s²·42317861 + s·11` | ✅ |
| 位置抖动：dx/ dz 用 `(nibble/15-0.5)·0.5`，dy 用 `(nibble/15-1)·0.2` | ✅ |
| 十字四边形顶点 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    颜色：r=(col>>16 & 0xff)/255、g=(col>>8 & 0xff)/255、b=(col & 0xff)/255
    种子：s0 = (x·3129871) ^ (z·116129781) ^ y；s = s0²·42317861 + s0·11（32 位回绕）
    抖动：dx=((s>>16 & 0xf)/15-0.5)·0.5、dy=((s>>20 & 0xf)/15-1)·0.2、dz=((s>>24 & 0xf)/15-0.5)·0.5

**易错点**：源平台 `long` 是 **32 位**（Android），种子必须用 i32 回绕；
用 i64 会得到完全不同的值（实测 4926967265550987324 vs -1289424836）；
偏移必须**直接比较增量**，从位置反推会引入浮点误差。

## 4. 映射设计

- `decompose_color` + `tallgrass_seed`(i32) + `tallgrass_offset` + `tallgrass_position`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：颜色 3 + 高草 3（含 nibble≥8 用例）；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/cross_plant.json：颜色 3 + 高草 3 全部一致 |
| 变异测试 | **11/11 捕获**（3 通道、4 个种子系数、dx/dy/dz、掩码） |
| 关键发现 1 | 源 long 是 32 位 → 必须 i32 wrapping，i64 结果完全不同 |
| 关键发现 2 | 从位置反推增量会有浮点误差，必须直接比较 offset |
| 关键发现 3 | 掩码变异需 nibble≥8 的用例（x=0,y=3,z=4） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| long 宽度 | Android 32 位 | i32 显式 | 行为等价 |
| 十字四边形 | Tesselator | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：Cactus/Stem/Torch 的几何生成。
