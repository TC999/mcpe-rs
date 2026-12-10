---
id: PORT-CLIENT-024
title: 横向滚动选择列表：命中/capXPosition/tick 惯性/拖拽选择（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/rolled_list.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_rolled_list.rs
  - tests/golden/gui/rolled_list.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-024.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/components/RolledSelectionListH.h
  - cpp/handheld/src/client/gui/components/RolledSelectionListH.cpp
depends_on: [PORT-CLIENT-023]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-024 · 横向滚动选择列表

## 1. 目标

移植 `RolledSelectionListH`：构造时的居中初值、`getMaxPosition`、x 命中（含 `-4` 偏移）、
`capXPosition` 的夹紧、`tick` 的惯性采样与 `getPos(alpha)`，以及鼠标拖拽/点击选择状态机。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 构造初值（`xo = xoo = (itemWidth-width)*0.5`） | ✅ |
| `getMaxPosition` / `getItemAtPosition` / `getItemAtXPositionRaw` | ✅ |
| `capXPosition`（夹紧 + 清惯性） | ✅ |
| `tick`（`_xinertia = _lastxoo - xoo`）与 `getPos` | ✅ |
| 鼠标：按下记录、拖拽位移、释放时的惯性夹紧与点击判定 | ✅ |
| `renderItem`/`renderHoleBackground`/贴图 | ❌ 子类与纹理，后续卡 |

## 3. 行为规格（Spec）

    构造：xo = xoo = (itemWidth-width)*0.5；dragState = DRAG_OUTSIDE(-2)；selectionX/lastSelection = -1
    命中：clickSlotPos = (int)(x - x0 - headerWidth + (int)xo - 4)；y∈[y0,y1] 时取 raw(x)，否则 -1；
      raw：slot = x/itemWidth，要求 slot>=0 且 x>=0 且 slot<count
    capX：MinX=(itemWidth-width)/2、MaxX=MinX+(count-1)*itemWidth；越界夹紧并清惯性
    tick：_xinertia = _lastxoo - xoo；_lastxoo = xoo；xoo = xo - xInertia
    鼠标按下：dragState==NO_DRAG 才记录 lastSelectionTime/lastSelection/selectionX；
      dragState>=0 时 xo -= dx 且 xoo = xo；随后 dragState=NORMAL
    鼠标释放：惯性夹到 [-20,20]；|惯性|≤2.0001 归零；|惯性|≤10 且 300ms 内且同槽且 |selectionX-xm|<10 → 选中，
      否则取消；dragState=NO_DRAG；xo=getPos(a)；最后 xDrag=xm 并 capX

**易错点**：`xo` 的夹紧会**连带清零惯性**（掩盖惯性差异，测试需避开夹紧区间）；
首次按下（`DRAG_OUTSIDE`）不会记录 `lastSelection`，必须先释放一次进入 `NO_DRAG` 才能点击选中。

## 4. 映射设计

- `RolledListH`（扁平字段 + `handle_mouse`，返回 (选中槽位, 是否取消)）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：构造 + 3 组上限 + 7 组命中 + 3 组 cap + 2 组 tick + 3 组 getPos + 13 步鼠标脚本 + 3 组惯性 + 偏移点击；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/rolled_list.json`：初值、上限、命中、cap、tick/getPos、鼠标脚本、惯性、偏移点击全部一致 |
| 变异测试 | **11/11 捕获**（构造 xo、上限漏 header、命中漏 -4、y 左开、raw 负数、cap 上限、tick 采样反、惯性上限、小惯性阈值、点击位移阈值、拖拽方向），`build/mutate_rolled_list.py` |
| 关键发现 | 惯性差异会被 `capX` 清零掩盖 → 惯性用例需令 `xoo=0` 落回可视区间；首次按下无法点击选中 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `renderItem`/预览图/边框 | 子类与纹理 | 未实现 | WorldSelectionList 内容另立卡 |
| `selectStart`/`selectCancel` 回调 | 子类钩子 | 以返回值表达 | 无对象系统 |

## 8. 开放问题

- **OPEN-Q-1**：`WorldSelectionList` 的条目渲染与 Tween 横向吸附。
