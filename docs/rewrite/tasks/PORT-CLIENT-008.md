---
id: PORT-CLIENT-008
title: 屏幕组件层：按钮集合/Tab 导航/点击分发/文本框焦点（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/screen.rs
  - crates/mc-client/tests/golden_screen_components.rs
  - tests/golden/gui/screen_components.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-008.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/Screen.h
  - cpp/handheld/src/client/gui/Screen.cpp
  - cpp/handheld/src/client/gui/components/TextBox.h
  - cpp/handheld/src/client/gui/components/TextBox.cpp
depends_on: [PORT-CLIENT-004]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-008 · 屏幕组件层

## 1. 目标

移植 `Screen` 的组件集合与事件分发：`updateTabButtonSelection`、`keyPressed` 的 Tab 导航、
`mouseClicked`/`mouseReleased` 的按钮分发、`lostFocus`，以及 `TextBox` 的焦点状态机。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `buttons`/`tabButtons`/`textBoxes` 集合与 `tabButtonIndex` | ✅ |
| `updateTabButtonSelection` | ✅ |
| `keyPressed`（ESC / Tab 前后 / OK 激活） | ✅ |
| `mouseClicked` / `mouseReleased` 分发与 `clickedButton` 追踪 | ✅ |
| `lostFocus` 与 `TextBox` 焦点 | ✅ |
| `Minecraft::setScreen`/声音/`platform->showKeyboard` 副作用 | ❌ 作为返回值/省略 |
| TextBox 的文本编辑与渲染（本版本 `render` 为空） | ❌ 与上游一致地不实现 |

## 3. 行为规格（Spec）

    updateTabButtonSelection：触摸屏直接返回；否则 tabButtons[i]->selected = (i == index)
    keyPressed：ESC→关闭；触摸屏→无；无 tab 直接返回；
      next：++index，越界归 0；prev：--index，-1 → count-1；
      ok：tabButtons[index]->active 时激活；最后调用 updateTabButtonSelection
    mouseClicked：仅左键；遍历按钮，命中即 setPressed + clickedButton=该按钮
    mouseReleased：无 clickedButton 或非左键→无；对 clickedButton 再次命中则激活并 released；清空

**易错点**：`mouseReleased` 只在**同一按钮再次命中**时才激活并 `released()`；
`updateTabButtonSelection` 在触摸屏下不执行（keyPressed 触摸屏提前返回）。

## 4. 映射设计

- `Screen` 增加 `buttons`/`tab_buttons`(下标集合)/`text_boxes`/`tab_button_index`/`clicked_button`
- `KeyAction { None, CloseScreen, Activate(idx) }` 表达源的副作用；`TextBox` 焦点 API 返回 bool
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：19 个事件的完整状态序列（tab 索引、选中/按下/焦点掩码、clickedButton、动作）；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/screen_components.json`：19 个事件状态串全部一致 |
| 变异测试 | **8/8 捕获**（选中掩码、next/prev 回绕、确认忽略 active、点击未记录、释放忽略按键、释放未清按下、失焦未生效），`build/mutate_screen_comp.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `setScreen`/声音/键盘显示 | 副作用 | 返回值/省略 | Minecraft/Platform 未移植 |
| TextBox 渲染/编辑 | 空实现（上游亦然） | 不实现 | 与源一致 |

## 8. 开放问题

- **OPEN-Q-1**：具体 Screen（暂停/背包/设置）与 `Minecraft` 应用对象。
