---
id: PORT-CLIENT-122
title: "完整物品栏交互：快捷栏、丢弃与方块选择屏"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/inventory_ui.rs
  - crates/mc-client/src/block_selection.rs
depends_on: [PORT-CLIENT-121, PORT-CLIENT-029]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

补齐快捷栏这一层物品栏交互（`Gui::handleClick/handleKeyPressed/tickItemDrop`），
并移植创造模式方块选择屏 `IngameBlockSelectionScreen` 的布局与交互。

## 2. 行为规格

- `getSlotIdAt`（Gui.cpp:129-145）：y 只接受 `[screenHeight-19, screenHeight]`，
  `xBase = 2 + screenWidth/2 - numSlots*10`，`slot = (x-xBase)/20`
- `handleClick`（:181-197）：仅左键；最后一格 → `SCREEN_BLOCKSELECTION`；
  否则 `selectSlot` 且 `itemNameOverlayTime = 0`
- `handleKeyPressed`（:199-219）：`c`(99) 减、`4` 加（上限 `numSlots-2`）、`d`(100) 开屏
- 数字键 1..9（Minecraft.cpp:695-700）：`slot = digit - 1`，范围 `[0, numSlots-2)`
- `tickItemDrop`（:447-471）：同一槽连续 40 tick 丢出；换槽或松开归零
- 闪烁槽（:737-746）：`since > 0.2` 失效；颜色 `0xffffff + ((0x51 - 0x50*cos(10*6.28*since)) << 24)`
- 方块选择屏布局（IngameBlockSelectionScreen.cpp:33-67）：
  `cols = creative ? 13 : 9`、`size = containerSize - 9`、`rows = 1 + (size-1)/cols`
- `getSlotPosX = width/2 - cols*10 + x*20 + 2`（:129-131）
- `getSlotPosY = (cols==9 ? 8 : 3) + y*slotHeight`，`slotHeight = cols==9 ? 22 : 20`（:133-137、:312-314）
- `getSelectedSlot`（:205-219）：`left = width/2 - cols*10`、`top = -4 + slotPosY(0)`
- 底板（:90-105）：9 列 `(0,0,182,22)`；13 列 `(0,0,162,22)` + `(102,0,100,22)`
- `selectSlotAndClose`（:256-267）：`moveToSelectionSlot(0, selected+9, true)` → `selectSlot(0)` → `flashSlot`

## 3. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 触摸屏槽位数 | `_numSlots` 按屏幕宽动态缩减 | 桌面固定 9 | 触摸 UI 另卡 |
| 方块选择屏的 3D 图标 | `renderGuiItemCorrect` 走 TileRenderer | 提供图集 UV，3D 分支另卡 | 依赖世界内渲染 |
| 丢弃后生成 ItemEntity | `inventory->dropSlot` | 只返回槽位，由调用方生成 | 实体层接口 |

## 4. 验收标准

- [x] 快捷栏命中/选中/闪烁/丢弃与源逐条一致
- [x] 方块选择屏的布局、命中、允许范围与底板几何与 C++ 逐位一致
- [x] 数字键与 `c`/`4`/`d` 全部接线到 `Game`
- [x] fmt / clippy 全绿

## 5. 证据

| 项 | 结果 |
|---|---|
| golden | `tests/golden/client/block_selection.json`（2 布局 + 2 槽位 y + 6 命中 + 4 允许 + 2 组几何） |
| 对拍 | `cargo test -p mc-client --test golden_block_selection` **2/2** |
| 单元 | `inventory_ui::tests` 6 项、`block_selection::tests` 9 项 |