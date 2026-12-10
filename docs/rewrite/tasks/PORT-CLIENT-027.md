---
id: PORT-CLIENT-027
title: 世界列表条目绘制：亮度衰减 / 四行文字 / 预览图（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/world_item.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_world_item.rs
  - tests/golden/gui/world_item.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-027.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/SelectWorldScreen.cpp
depends_on: [PORT-CLIENT-026]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-027 · 世界列表条目绘制

## 1. 目标

移植 `WorldSelectionList::renderItem`：按条目离屏幕中心的距离计算亮度系数，产出两种文字颜色、
四行文字位置，以及 64×48 预览图四边形。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `a0 = max(1.1 - |w/2-cx|*0.0055, 0.2)` 并夹到 1 | ✅ |
| 两种颜色 `(int)(255*a0)*0x010101` / `(int)(140*a0)*0x010101` | ✅ |
| 四行文字（行距 10）的顶点 | ✅ |
| 预览图四边形（center±32、IY=y-8、高 48） | ✅ |
| 纹理绑定与预览图加载 | ❌ 源中预览加载被禁用，恒为默认图 |

## 3. 行为规格（Spec）

    centerx = x + itemWidth/2
    a0 = Max(1.1 - |width/2 - centerx| * 0.0055, 0.2)；若 >1 则取 1
    textColor = (int)(255*a0) * 0x010101；textColor2 = (int)(140*a0) * 0x010101
    TY = y + 42；TX = centerx - itemWidth/2 + 5；四行分别为 color1、color2、color2、color2，行距 10
    预览图：x∈[centerx-32, centerx+32]，y∈[y-8, y-8+48]，颜色 = textColor

**易错点**：亮度系数**先取 max 再夹 1**（下限 0.2、上限 1.0）；颜色用整数乘 `0x010101` 制造灰度；
预览图纵向跨度是 **48**（含偏移 -8）。

## 4. 映射设计

- `item_layout` / `item_texts` / `item_image_quad`（复用 `Font` 与 `GuiComponent`）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：3 组几何/颜色 + 四行文字顶点 + 预览图顶点；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/world_item.json`：几何/颜色 3 组、四行文字与预览图顶点全部一致 |
| 变异测试 | **11/11 捕获**（亮度基数/衰减/下限/夹紧、两种颜色、文字 x/y、行距、预览图 y/半宽），`build/mutate_world_item.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 预览图纹理 | 加载被注释 → 默认图 | 只做四边形几何 | 纹理后端另行接线 |

## 8. 开放问题

- **OPEN-Q-1**：容器屏（Chest/Furnace/Armor）与 `ScrollingPane`。
