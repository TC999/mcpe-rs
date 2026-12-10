---
id: PORT-CLIENT-016
title: 可滚动选择列表：上限/命中/拖拽惯性/可见行/选中几何（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/selection_list.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_selection_list.rs
  - tests/golden/gui/selection_list.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-016.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/components/ScrolledSelectionList.h
  - cpp/handheld/src/client/gui/components/ScrolledSelectionList.cpp
depends_on: [PORT-CLIENT-015]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-016 · 可滚动选择列表

## 1. 目标

移植 `ScrolledSelectionList` 的滚动几何与交互状态机：`getMaxPosition`、`getItemAtPosition`、
`capYPosition`、拖拽/惯性与双击判定、可见行筛选、选中行高亮与上下渐隐条。

## 2. 范围边界

| 项 | 本卡 |
|---|---|---|
| 构造字段与 `setRenderHeader`/`setRenderSelection` | ✅ |
| `getMaxPosition` / `getItemAtPosition` / `capYPosition` | ✅ |
| 鼠标拖拽状态机（`DRAG_OUTSIDE/SKIP/NORMAL/NO_DRAG`）与双击 | ✅ |
| 可见行筛选、选中行高亮、上下渐隐条 | ✅ |
| `renderItem`/`renderHeader`/`renderDecorations` 等子类回调 | ❌ 各屏幕自行实现 |
| `renderDirtBackground`/`renderHoleBackground` | ❌ 纹理平铺，后续卡 |

## 3. 行为规格（Spec）

    getMaxPosition = items*itemHeight + headerHeight
    getItemAtPosition：x∈[w/2-110, w/2+110]；slot = (int)(y - y0 - header + (int)yo - 4) / itemHeight，越界 -1
    capYPosition：max = getMaxPosition() - (y1-y0-4)；max<0 时 max/=2；yo 夹到 [0, max]
    鼠标：按下命中 → 首次置 SKIP；再按 → 记录 selectionY/时间并转 NORMAL；NORMAL 下按 → yo-=Δ、惯性+=Δ；
      释放 → 若 |惯性|<2 归零；若 300ms 内且 |selectionY-ym|<itemHeight 则选中该槽；状态回 NO_DRAG、yo-=惯性；
      最后惯性*=0.75、yDrag=ym、cap
    可见行：rowBaseY=(int)(y0+4-(int)yo)；y=rowBaseY+i*itemHeight+header；h=itemHeight-4；剔除 y>y1 或 y+h<y0

**易错点**：拖拽必须**先释放一次**把状态置 `NO_DRAG`，否则永远进不了 `NORMAL`；
`(int)clickSlotPos / itemHeight` 是**先截断再整除**。

## 4. 映射设计

- `SelectionList` 结构 + `handle_mouse`（返回被选槽位）+ `visible_rows`/`selected_row_quad`/`fade_quads`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：3 组上限 + 7 组命中 + 7 组 cap + 17 个鼠标事件 + 2 组可见行 + 选中行/渐隐顶点；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/selection_list.json`：上限/命中/cap/鼠标状态串/可见行/高亮与渐隐顶点全部一致 |
| 变异测试 | **10/10 捕获**（上限漏 header、命中右界、cap 半程/负值、拖拽首态、惯性衰减、双击窗口、高亮色、渐隐 alpha、可见行过滤），`build/mutate_selection_list.py` |
| 关键发现 | 需先「按下-释放」一次进入 `NO_DRAG`，才有 NORMAL 拖拽；需 340ms 的释放才能覆盖 300ms 窗口 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `renderItem` 等虚函数 | 子类实现 | 未建模 | 由具体屏幕卡覆盖 |
| 滚轮/键盘 | 其它分支 | 未建模 | 后续卡 |

## 8. 开放问题

- **OPEN-Q-1**：`SelectWorldScreen` 基于本列表的具体条目与按钮。
