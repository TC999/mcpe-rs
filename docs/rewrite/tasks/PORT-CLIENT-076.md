---
id: PORT-CLIENT-076
title: 弓瞄准与空手变换（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/hand_bow.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_hand_bow.rs
  - tests/golden/client/hand_bow.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-076.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/ItemInHandRenderer.cpp
depends_on: [PORT-CLIENT-075]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-076 · 弓瞄准与空手变换

## 1. 目标

移植 render 的两条分支：弓瞄准（pow 公式/抖动/缩放）与空手（摆动/固定变换，系数与持物不同）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 弓：`pow = (p²+2p)/3`、clamp 1、抖动 `sin((t-0.1)·1.3)·0.01·(pow-0.1)`、z/scale | ✅ |
| 空手：摆动 `(-s2·0.3, sin(sq·2π)·0.4, -s1·0.4)`、固定 `(0.64, -0.6-(1-h)·0.6, -0.72)`、旋转 45/ s2·70/ -s3·20 | ✅ |
| GL 矩阵、手部模型绘制 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    弓：timeHeld = useDur - (useItemDur - a + 1)；pow = (p²+2p)/3 且 clamp 1；
      pow>0.1 时抖动；z = pow·0.1；scaleY = 1+pow·0.2
    空手：摆动系数 0.3/0.4/0.4；固定 (0.8d, -0.75d-(1-h)·0.6, -0.9d)；旋转 45、s2·70、-s3·20

**易错点**：空手与持物的**系数不同**（0.3/0.4/0.4 vs 0.4/0.2/0.2；0.75d vs 0.65d）；
倍率是 `s2·70`（正）而持物是 `-s2·20`。

## 4. 映射设计

- `BowAim` + `bow_aim`；`EmptyHandTransform` + `empty_hand_transform`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：弓 4 组（含截断与抖动阈值）+ 空手 1 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/hand_bow.json：弓 4 组 + 空手 1 组全部一致 |
| 变异测试 | **9/9 捕获**（pow 公式、截断、抖动阈值/频率、z/scale、空手摆动/固定/旋转） |
| 关键发现 | pow 截断需 pow>1 的用例（useDur 60）；抖动阈值需 pow∈(0.1,0.2]（timeHeld=4） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| GL 矩阵/手部模型 | 状态机 | 参数化输出 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：renderItem 的物品模型（方块/工具/普通三姿势）。
