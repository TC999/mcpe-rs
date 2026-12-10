---
id: PORT-CLIENT-109
title: 告示牌渲染（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/sign_render.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_sign_render.rs
  - tests/golden/client/sign_render.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-109.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/tileentity/SignRenderer.cpp
depends_on: [PORT-CLIENT-108]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-109 · 告示牌渲染

## 1. 目标

移植 SignRenderer 的尺寸、站立/贴墙两种变换、文字行排版。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| size = 16/24；NUM_LINES = 4 | ✅ |
| 站立牌：`rot = data*360/16` 取负 | ✅ |
| 贴墙牌：face 2→180、4→90、5→-90，额外 `(0,-5/16,-7/16)` | ✅ |
| 文字层：`s = 1/60*size`、translate `(0, 0.5size, 0.07size)` | ✅ |
| 行偏移从 `NUM_LINES*-5` 起，步进 10 | ✅ |
| 选中行前后加尖括号 | ✅ |
| 字体绘制与模型顶点 | ❌ 依赖字体/模型层 |

## 3. 行为规格（Spec）

    尺寸：SIGN_SIZE = 16/24；行数 4
    站立：translate(x+0.5, y+0.75·size, z+0.5)；rot = -(data·360/16)
    贴墙：同平移；rot 按 face（2→-180、4→-90、5→90）；再 translate(0, -5/16, -7/16)
    文字：s = size/60；translate(0, 0.5·size, 0.07·size)；行 y 从 -20 起每行 +10
    选中行文本加前后尖括号

**易错点**：站立牌旋转是**每 16 分量 = 22.5 度**（`data*360/16`，不是 `data*22`）；
所有旋转都**取负**；贴墙牌的额外平移在旋转**之后**。

## 4. 映射设计

- SIGN_SIZE/NUM_LINES + sign_standing_rotation/wall_rotation + 两种 transform + sign_text_layer + sign_line_offsets + sign_line_text
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 站立旋转 + 1 站立变换 + 4 贴墙旋转 + 1 贴墙变换 + 1 文字层 + 1 行偏移 + 2 文字包装；
2. 变异测试：≥12 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/sign_render.json：14 组变换/排版全部一致 |
| 变异测试 | **16/16 捕获**（2 常量、站立两处、贴墙三处、站立 y、贴墙 y/z、文字 s/y/z、行起始/步进、选中包装） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 字体绘制 | Font::draw | 未实现 | 依赖字体层 |

## 8. 开放问题

- **OPEN-Q-1**：告示牌模型的 cube2 可见性对站立/贴墙的区分。
