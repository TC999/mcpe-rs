---
id: PORT-CLIENT-007
title: HUD 槽位与文字：getSlotIdAt/getSlotPos/getRectangleArea/数量文本/选中名淡出（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/hud.rs
  - crates/mc-client/src/font.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_hud.rs
  - tests/golden/gui/hud.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-007.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/Gui.cpp
  - cpp/handheld/src/client/gui/Gui.h
depends_on: [PORT-CLIENT-003, PORT-CLIENT-004]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-007 · HUD 槽位与文字

## 1. 目标

移植 HUD 的纯逻辑：槽位命中（含 GUI 缩放换算）、槽位位置、矩形区域、像素对齐、
数量文本（`1/2/99+` 与无穷符号 `(char)157`）、`cubeSmoothStep` 与「选中物品名」淡出。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `getSlotIdAt` / `getSlotPos` / `getNumSlots` | ✅ |
| `getRectangleArea`（三种 extendSide） | ✅ |
| `floorAlignToScreenPixel` | ✅ |
| `itemCountItoa`（含 `99+`） | ✅ |
| `cubeSmoothStep` | ✅ |
| `renderSlotText`（数量 + 无穷符号） | ✅ |
| `renderOnSelectItemNameText`（alpha 淡出） | ✅ |
| `renderToolBar` 的贴图/物品渲染 | ❌ 依赖 ItemRenderer/Textures，后续卡 |

## 3. 行为规格（Spec）

    getSlotIdAt：屏幕坐标 * InvGuiScale 取整；y 需在 [screenH-19, screenH]；
      xBase = 2 + screenW/2 - slots*10；slot = (x-xBase)/20，越界返回 -1
    getSlotPos：screenW/2 - slots*10 + slot*20, screenH - 22
    getRectangleArea：pCenterX = 2 + w/2；pHalfWidth = (1 + slots*10+3)*GuiScale；pH = 25*GuiScale
    floorAlignToScreenPixel：(int)(v*GuiScale)*InvGuiScale
    itemCountItoa：<0 空；<10 一位；<100 两位；否则 "99+"
    renderSlotText：count<=1 不画；hasFinite ? itoa : 单字节 157；颜色 0xffcccccc / 0x60cccccc
    renderOnSelectItemNameText：overlay<1 时绘制；overlay>0.75 时 alpha = (int)(smoothStep((0.25-(t-0.75))*4)*255)

**易错点**：名字绘制的 x 是 `screenWidth/2 - width/2`（两者都除以 2）；
`cubeSmoothStep` 的 min/max 参数**未使用**；无穷符号是单字节 157（非 UTF-8）。

## 4. 映射设计

- `HudLayout` 承载 slots/屏幕尺寸/缩放；`Font` 增加 `draw_slow_bytes` 以支持非 UTF-8 字节
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：槽位 9 点、位置 3、矩形 3、对齐 4、itoa 10、smooth 5、文本 5 组、名字 7 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/hud.json`：状态量与顶点全部一致 |
| 变异测试 | **10/10 捕获**（槽位高度/宽度/起点、矩形边距、像素截断、99+、smoothstep、数量阈值、淡出阈值、alpha 位移），`build/mutate_hud.py` |
| 关键发现 | 需补**边界用例**（scaled y=142 与 overlay=0.72）才能覆盖两个阈值变异 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `renderToolBar` 贴图与物品 | ItemRenderer/Textures | 未实现 | 依赖未移植模块 |

## 8. 开放问题

- **OPEN-Q-1**：`Gui::render` 的 HUD 总装与物品图标渲染。
