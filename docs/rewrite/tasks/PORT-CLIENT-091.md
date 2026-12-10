---
id: PORT-CLIENT-091
title: 方块面 UV 与顶点（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/face_uv.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_face_uv.rs
  - tests/golden/client/face_uv.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-091.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-082]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-091 · 方块面 UV 与顶点

## 1. 目标

移植 renderFace* 的通用 UV 计算（按形状偏移 + 越界回退）与顶点生成。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| UV：`(xt + xx0·16)/256`、`u1` 减 0.01 | ✅ |
| 越界回退：`xx0<0 || xx1>1` → `(xt + {0,1}·15.99)/256` | ✅ |
| 顶点：`x + xx0` 等 | ✅ |
| 顶点写入 Tesselator / AO 颜色 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    xt = (tex & 0xf) << 4；yt = tex & 0xf0
    u0 = (xt + x0·16)/256；u1 = (xt + x1·16 - 0.01)/256；v 同理用 yt/z
    若 x0<0 或 x1>1 → u0 = xt/256、u1 = (xt+15.99)/256（v 同理）
    顶点：x0'=x+xx0、x1'=x+xx1、y0'=y+yy0、z0'=z+zz0、z1'=z+zz1

**易错点**：`u1` 减 0.01（防纹理渗色）但回退分支**不减**；
回退用 15.99 而非 16；`0.0 * 15.99` 恒 0 属等价变异（不能用来测回退值）。

## 4. 映射设计

- FaceUv + face_uv + face_verts + row_y
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：5 组 UV + 1 组顶点 + 作物行 y；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/face_uv.json：7 组 UV/顶点/行偏移全部一致 |
| 变异测试 | **11/11 捕获**（两掩码、两减量、除数、两越界判据、两回退值、顶点、行偏移） |
| 关键发现 | `0.0 * 15.99` 恒 0，改它是等价变异；须改 `1.0 * 15.99` 才能观测 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| Tesselator 顶点写入 | 流式 API | 返回值 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：AO（ambient occlusion）四角颜色的计算。
