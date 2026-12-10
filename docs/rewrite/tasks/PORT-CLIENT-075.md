---
id: PORT-CLIENT-075
title: 手持物品变换数学（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/hand_transform.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_hand_transform.rs
  - tests/golden/client/hand_transform.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-075.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/ItemInHandRenderer.cpp
depends_on: [PORT-CLIENT-074]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-075 · 手持物品变换数学

## 1. 目标

移植 ItemInHandRenderer::render 的变换参数：摆动三角量、非使用平移、固定平移/旋转、吃/喝进度。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| swing/sqrtSwing/swing3/swing1/swing2 | ✅ |
| 非使用摆动平移 `(-s2*0.4, sin(sq*2π)*0.2, -s1*0.2)` | ✅ |
| 固定平移 `(0.7d, -0.65d-(1-h)*0.6, -0.9d)`，d=0.8 | ✅ |
| 固定旋转 45°Y / -s3*20°Y / -s2*20°Z / -s2*80°X | ✅ |
| 吃/喝 `t`、`is`（9 次方）、`iss` | ✅ |
| GL 矩阵调用与物品模型绘制 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    swing = 无摆动时 0，否则 attackAnim；sqrtSwing = sqrt(swing)；
    swing3 = sin(swing²π)、swing1 = sin(swingπ)、swing2 = sin(sqrtSwing·π)
    非使用平移：(-s2·0.4, sin(sqrtSwing·2π)·0.2, -s1·0.2)
    固定平移：x=0.56、y=-0.52-(1-h)·0.6、z=-0.72
    固定旋转：45、-s3·20、-s2·20、-s2·80（度，Y/Y/Z/X）
    吃/喝：t = left - a + 1；progress = 1 - t/duration；is = (1-progress)^9；iss = 1 - is

**易错点**：`is` 是 **9 次方**（三次立方叠加）；swing3 用 `swing²`、swing1 用 `swing`、swing2 用 `sqrt(swing)`；
固定 y 含 `(1-h)*0.6` 高度项。

## 4. 映射设计

- `SwingParams` + `swing_params`/`swing_translate`/`fixed_translate`/`fixed_rotations`/`eat_drink_progress`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：摆动 2 + 摆动平移 1 + 固定平移 2 + 固定旋转 1 + 吃/喝 1；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/hand_transform.json：7 组变换全部一致 |
| 变异测试 | **10/10 捕获**（无摆动置零、swing3/swing1 次数、摆动 y 系数、d 系数、高度项、两个旋转、t 偏移、is 次数） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| GL 矩阵/模型 | 状态机 | 参数化输出 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：物品模型绘制与手部模型摆动。
