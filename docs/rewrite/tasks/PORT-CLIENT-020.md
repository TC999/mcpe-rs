---
id: PORT-CLIENT-020
title: 选项 UI：OptionsGroup 布局 / OptionsItem / Slider 几何与步进（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/options_ui.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_options_ui.rs
  - tests/golden/gui/options_ui.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-020.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/components/OptionsGroup.h
  - cpp/handheld/src/client/gui/components/OptionsGroup.cpp
  - cpp/handheld/src/client/gui/components/OptionsItem.cpp
  - cpp/handheld/src/client/gui/components/Slider.cpp
depends_on: [PORT-CLIENT-019]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-020 · 选项 UI

## 1. 目标

把选项数据层接到 UI：`OptionsGroup` 的分组布局链、`OptionsItem` 的行内右对齐与标签偏移、
开关按钮的 `ImageDef` 尺寸，以及 `Slider` 的滑条几何、拖拽夹紧与步进取整。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `OptionsGroup::setupPositions`（行高/宽度/累计高度） | ✅ |
| `OptionsItem::setupPositions` 与标签 y 偏移 | ✅ |
| `createToggle` 的 ImageDef 尺寸（39×0.7 / 20×0.7 截断） | ✅ |
| `Slider` 构造（进度百分比 / 步号），`render` 的条/刻度/handle | ✅ |
| `mouseClicked` / `mouseReleased`（步进取整）/ `tick` 拖拽夹紧 | ✅ |
| `OptionsScreen` 的滚动与分组装配、`Slider` 贴图绘制 | ❌ 后续卡 |

## 3. 行为规格（Spec）

    Group：curY = y+10；每行 width = groupWidth-5、x = groupX+10、y = curY；curY += 行高+3；组高 = curY
    Item：子元素 x = x + width - 子宽 - 15；y 逐行累加；行高 = 累加高度；标签 y = (高-8)/2
    Toggle 尺寸：(int)(39*0.7)=27、(int)(20*0.7)=14
    Slider(progress)：percentage = (value-min)/(max-min)；bar 内缩 5、y+6..y+9；
      handleX = xStart + (int)(percentage*barWidth) - 4；进度值 = p*(max-min)+min
    Slider(step)：percentage 置 0、按当前值查步号；释放时 cur = floor(p*(n-1)+0.5)，
      索引夹到 n-1，percentage = cur/(n-1)
    tick 拖拽：p = (xm-x)/width，夹到 [0,1]

**易错点**：handle 偏移是 `- handleSizeX/2`（9/2 → 4）；步进取整用 `floor(p*(n-1)+0.5)`；
行内子元素是**右对齐**（`x + width - 子宽 - 15`）。

## 4. 映射设计

- `OptionsGroup`/`OptionsItem`/`ItemChild`/`Slider`/`SliderType` + `toggle_image_size`
- 新增依赖：无；unsafe：无

## 5. 验收标准（Criteria）

1. golden 对拍：组布局 1 + 开关尺寸/标签 2 + 滑条条/handle/拖拽 3 组 + 步进初始化/刻度/释放 3 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/options_ui.json`：布局串、尺寸、滑条顶点与数值全部一致 |
| 变异测试 | **10/10 捕获**（组起始 y/行宽/间距、行内 x、标签偏移、开关尺寸、滑条内缩、handle 偏移、步进取整、拖拽夹紧），`build/mutate_options_ui.py` |
| 关键发现 | 拖拽夹紧变异需 **p∈(1,2)** 的拖拽用例（p=2.9 会被两者同样夹到 1） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `OptionsItem` 的实际子控件 | OptionButton/Slider | 尺寸/高度占位 | 绘制由 004/本卡滑条覆盖 |
| `OptionsScreen` 滚动 | ScrolledSelectionList 子类 | 未实现 | 后续卡 |

## 8. 开放问题

- **OPEN-Q-1**：`OptionsScreen` 的分组装配与滚动。
