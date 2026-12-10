---
id: PORT-CLIENT-028
title: 滚动网格面板：列行推导/命中/内容尺寸/滚动条几何与选中（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/scrolling_pane.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_scrolling_pane.rs
  - tests/golden/gui/scrolling_pane.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-028.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/components/ScrollingPane.h
  - cpp/handheld/src/client/gui/components/ScrollingPane.cpp
depends_on: [PORT-CLIENT-027]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-028 · 滚动网格面板

## 1. 目标

移植 `ScrollingPane` 的几何与滚动条：构造时列/行推导与滚动条初值、`getItemForPos`（含 Wrap）、
`getGridItemFor_slow` 的可视判定、`adjustContentSize`、横/纵向滚动条几何、淡入淡出、选中语义。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 构造：`columns = columns>0 ? columns : bbox.w/itemBbox.w`（≤0 → 1）、`rows = 1+(n-1)/columns` | ✅ |
| 滚动条初值（厚度 7/3、贴边） | ✅ |
| `getItemForPos` / `getGridItemFor_slow` | ✅ |
| `adjustContentSize`（取 max） | ✅ |
| `updateHorizontal/VerticalScrollIndicator`（含越界回弹分支） | ✅ |
| `updateScrollFade`（源中自增在条件下）与 `_onSelect`/`setSelected` | ✅ |
| 触摸拖拽物理、`stepThroughDecelerationAnimation`、渲染 | ❌ 物理/渲染另立卡 |

## 3. 行为规格（Spec）

    columns = columns>0 ? columns : bbox.w/itemBbox.w；若 ≤0 取 1；rows = 1 + (numItems-1)/columns
    vScroll：x = bbox.x+bbox.w-7/3、y=0、w=h=7/3；hScroll：x=0、y=bbox.y+bbox.h-7/3
    getItemForPos：屏幕坐标先减 bbox；加 fpx/fpy；Wrap 时对 (itemW*columns)/(itemH*rows) 取模；
      xf = x/itemW，id = y*columns + x
    getGridItemFor_slow：bxx = bbox.x - fpx + frac(nw)、byy 同理；可视 = x∈[nw.x, se.x] 且 y∈[nw.y, se.y]
    adjustContentSize：w = max(itemW*cols, bbox.w)、h = max(itemH*rows, bbox.h)
    指示器：c = (未锁轴且显示滚动条) ? 3*2 : 1；d = max(34/3, floor(0.5 + (size/content)*(size-c)))；
      越界正偏移 → d = floor(0.5+max(d-off, thickness))、位置 1；越界负偏移 → 反向补偿并贴尾
    淡入淡出：fading==1 时 alpha += 0.33（≥1 夹到 1 并结束）；fading==0 时 alpha -= 0.10（≤0 归零结束）

**易错点**：`updateScrollFade` 的自增/自减**写在条件表达式里**（先加再判断）；
滚动条 `d` 的越界分支会把 `d` 改成 `floor(0.5+max(d-offset, 7/3))`，从而**低于**最小长度。

## 4. 映射设计

- `ScrollingPane`（几何子集）+ `GridItem`/`ScrollBar`/`IntRect`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组构造 + 4 组命中 + 5 组网格可视 + 内容尺寸 + 3 组指示器 + 大内容 + 淡入/淡出各 5 + 选中 4 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/scrolling_pane.json`：列行、滚动条、命中、可视性、内容尺寸、指示器、淡入淡出、选中全部一致 |
| 变异测试 | **14/14 捕获**（列兜底、行公式、厚度、hScroll.y、Wrap、屏幕归一、可视上界、内容 max、最小长度、末端尺寸、渐隐增量/减量、多选写入、单选清空），`build/mutate_scrolling_pane.py` |
| 关键发现 | 大内容用例必须用**负向界内偏移**（正向偏移走回弹分支会覆盖 `d`）；可视上界需 bbox 宽 192 才出现 x==se.x |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 拖拽/减速物理 | 加速度/摩擦/回弹 | 未实现 | 另立卡（需事件时间序列） |
| 渲染与 scissor | GL 调用 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：`stepThroughDecelerationAnimation` 的物理与回弹。
