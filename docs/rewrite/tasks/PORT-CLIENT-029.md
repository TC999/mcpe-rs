---
id: PORT-CLIENT-029
title: 物品栏面板：槽位着色/标记条/滚动条/onSelect 闪烁（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/inventory_pane.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_inventory.rs
  - tests/golden/gui/inventory.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-029.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/components/InventoryPane.cpp
  - cpp/handheld/src/client/gui/components/InventoryPane.h
depends_on: [PORT-CLIENT-028]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-029 · 物品栏面板

## 1. 目标

移植 `InventoryPane::renderBatch` 的槽位着色决策、标记进度条、`drawScrollBar`、
`onSelect` 的门禁与闪烁计时，以及计数文本的位置换算。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 槽位颜色：禁用灰 `(64,64,64,255)` / 闪烁 `255-ticks*15` / 空栈 `alpha=0x60` | ✅ |
| 标记条两段填充（灰底 + 绿/暗绿） | ✅ |
| `drawScrollBar`（`(alpha<<24)|0xaaaaaa`、贴右） | ✅ |
| `onSelect` 门禁（`isAllowed && addItem`）与 `lastItemTicks=7` | ✅ |
| 计数文本 `k=0.5*GuiScale` + `floorAlign` | ✅ |
| 物品图标/数量文本绘制、GL scissor、贴图 | ❌ 依赖 CLIENT-011 与后端 |

## 3. 行为规格（Spec）

    颜色：!allowed → (64,64,64,255)；allowed && count<=0 → alpha 0x60，否则 0xff；
      lastItemTicks>0 且该槽 → 灰阶 255-ticks*15
    标记条：y0 = y-5、y1 = y0+2；先 0xff606060 全长，再 0xff00ff00（type 1）或 0xff476543
    滚动条：alpha<=0 不画；颜色 (int)(255*alpha)<<24 | 0xaaaaaa；x∈[bbox右-sb.w, bbox右]
    onSelect：allowed && addItemOk → lastItemIndex=id、lastItemTicks=7；恒返回 false
    计数文本：k = 0.5*GuiScale；pos = floorAlign(k*(xf+border+3))，其中 floorAlign(v)=(int)(v*GuiScale)*InvGuiScale

**易错点**：`alpha` 的 0x60 条件是 `count <= 0`（不是 `<0`）；计数位置要**乘两次** GuiScale
（`k` 已含 0.5*scale，`floorAlign` 内再乘 scale）。

## 4. 映射设计

- `slot_color` / `marker_quads` / `draw_scroll_bar` / `on_select` / `count_text_pos` + `GuiScale`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：5 组颜色 + 2 组标记条顶点 + 2 组滚动条 + 3 组 onSelect/tick + 2 组计数位置；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/inventory.json`：颜色、标记条/滚动条顶点、onSelect 与 tick、计数位置全部一致 |
| 变异测试 | **11/11 捕获**（禁用灰、alpha 判据、闪烁步长、标记 y/高、type2 色、滚动条颜色/alpha、闪烁值、onSelect 门禁、k 系数），`build/mutate_inventory.py` |
| 关键发现 | 计数位置差一次 `GuiScale` 会整体偏 3 倍（初版生成器即踩到）；`ticks>=0` 与 `>0` 在 0 处等价 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录（Differences）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 物品图标/数量 | `ItemRenderer::renderGuiItem` | 未实现 | 已由 CLIENT-011 覆盖，接线待后端 |
| GL scissor/混合 | 直接调用 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：容器屏（Chest/Furnace/Armor）的具体装配。
