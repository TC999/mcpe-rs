---
id: PORT-CLIENT-004
title: 按钮组件：Button 命中/状态机 + 背景/文字渲染（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/button.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_button.rs
  - tests/golden/gui/button.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-004.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/components/Button.h
  - cpp/handheld/src/client/gui/components/Button.cpp
  - cpp/handheld/src/client/gui/components/GuiElement.h
depends_on: [PORT-CLIENT-003]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-004 · 按钮组件

## 1. 目标

移植 `GuiElement` 字段与 `Button`（桌面态）：命中测试、按下/释放状态机、
`renderBg`（两次 9-slice blit）、`renderFace`（按状态选色的居中文字）与 `BlankButton`。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `GuiElement` 字段与 `pointInside` | ✅ |
| `clicked` / `isInside` / `hovered` / `getYImage` / `setPressed` / `released` | ✅ |
| `renderBg`（`gui/gui.png` 两次 blit） | ✅ |
| `renderFace`（inactive 0xffa0a0a0 / hover|selected 0xffffa0 / 普通 0xe0e0e0） | ✅ |
| `BlankButton`（visible=false） | ✅ |
| `Touch::TButton` / `THeader`（touchgui.png 9-slice） | ❌ 触摸 UI 卡 |
| 纹理绑定与 GL 颜色状态 | ❌ 后端卡 |

## 3. 行为规格（Spec）

    clicked = active && isInside；isInside 为左闭右开 [x, x+w) × [y, y+h)
    hovered = touchscreen ? (currentlyDown && isInside) : false
    getYImage = active ? (hovered ? 2 : 1) : 0
    renderBg：yImage = getYImage(selected || hovered)；
      左半 blit(x, y, 0, 46+yImage*20, w/2, h, 0, 20)
      右半 blit(x+w/2, y, 200-w/2, 46+yImage*20, w/2, h, 0, 20)
    renderFace：居中点 (x+w/2, y+(h-8)/2)，颜色按 active / hover|selected 选择
    render = renderBg + renderFace

**易错点**：右半 blit 的纹理 x 是 `200 - w/2`（不是 0）；`selected` 也参与 yImage 与文字高亮。

## 4. 映射设计

- `GuiElement { active, visible, x, y, width, height }` + `Button { elem, id, msg, selected, currently_down }`
- `touchscreen` 作为输入（`Minecraft::useTouchscreen` 未移植）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 种背景态 + 3 种文字态 + 命中/悬停矩阵 + 非激活命中；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/button.json`：7 组顶点逐位 + 11 组状态值一致 |
| 变异测试 | **8/8 捕获**（clicked active、右闭、yImage、背景漏 selected、inactive 色、右半 sx、文字 cy、hovered 反转），`build/mutate_button.py` |
| 关键发现 | 需要**非激活按钮**用例才能覆盖 `clicked` 的 active 判定（否则等价变异） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `Minecraft*` 参数 | 读 font/textures/useTouchscreen | 输入参数 | Minecraft 未移植 |
| Touch 变体 | touchgui.png 9-slice | 略 | 触摸 UI 卡 |

## 8. 开放问题

- **OPEN-Q-1**：TextBox 与触摸组件另行成卡。
