---
id: PORT-CLIENT-032
title: 盔甲屏：面板/按钮/预览布局 + 装备搬运决策（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/armor_screen.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_armor.rs
  - tests/golden/gui/armor.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-032.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/ArmorScreen.cpp
  - cpp/handheld/src/client/gui/screens/ArmorScreen.h
  - cpp/handheld/src/client/gui/screens/BaseContainerScreen.h
depends_on: [PORT-CLIENT-030, PORT-CLIENT-029]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-032 · 盔甲屏

## 1. 目标

移植 `ArmorScreen` 的可测逻辑：`setupPositions` 的面板/四个盔甲按钮/玩家预览几何、
`updateItems` 的盔甲筛选、`addItem`/`takeAndClearSlot` 的搬运与「背包满则丢弃」、
`canMoveToSlot` 与点击动作。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 布局：`maxWidth = width/1.8 - 2*Bx`、列数、面板/按钮/背景几何 | ✅ |
| `updateItems`（从 `MAX_SELECTION_SIZE` 起筛盔甲） | ✅ |
| `addItem`（装备、清空背包槽、旧装备回背包或丢弃、`doRecreatePane`） | ✅ |
| `takeAndClearSlot`（背包满 → 丢弃；空位数变化才重建） | ✅ |
| `canMoveToSlot`、`buttonClicked` 动作 | ✅ |
| 玩家模型渲染、NinePatch、InventoryPane 绘制 | ❌ 依赖未移植模块/贴图 |

## 3. 行为规格（Spec）

    布局：ITEM_SIZE = 32（24+2*4）；maxWidth = (int)(w/1.8) - 20；列数 = maxWidth/32；
      面板 = (realBx, 26+By, realWidth, h-6-6-28)；按钮 x = paneWidth、y = pane.y+24i、20×20；
      玩家背景 x = (paneWidth+20) + xw/10、w = xw - (xw/10)*2
    updateItems：仅 i ≥ 9 且 isArmor 的物品进入列表
    addItem：非盔甲返回 false；否则装备到 item.slot，清空该背包槽；旧装备先回第一个空槽，无空槽则丢弃
    takeAndClearSlot：无装备直接返回；否则回背包或丢弃并清空槽位；空位数变化才置 doRecreatePane
    canMoveToSlot：isArmor && item.slot == slot

**易错点**：ITEM_SIZE 是 **32**（24+2×4）而不是 24；`updateItems` 从**快捷栏之后**开始；
旧装备「先回背包、满则丢弃」的顺序不能颠倒。

## 4. 映射设计

- `setup_positions` + `ArmorState`（背包/装备/掉落/重建标记）+ `ItemView`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：2 组布局 + 过滤 + addItem + 满背包取下 + 4 组 canMove + 6 组点击；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/armor.json`：布局串、筛选结果、搬运结果、可移动判定、点击动作全部一致 |
| 变异测试 | **13/13 捕获**（宽比、面板 y/h、按钮间距、背景 1/10、背景宽、快捷栏起点、盔甲过滤、旧装备回包、槽位判定、清槽、重建标记、关闭 id），`build/mutate_armor.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 玩家模型/NinePatch/图标绘制 | GL 与纹理 | 未实现 | 依赖未移植模块 |
| `drop()`/`inventory->add` | 真实物品操作 | 掉落列表/空槽定位 | 物品系统以简化模型表达 |

## 8. 开放问题

- **OPEN-Q-1**：Chest/Furnace 等其余容器屏。
