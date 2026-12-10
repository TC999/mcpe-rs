---
id: PORT-CLIENT-010
title: HUD 总装与消息队列：Gui::render 步骤/tick/addMessage（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/hud.rs
  - crates/mc-client/tests/golden_gui_frame.rs
  - tests/golden/gui/gui_frame.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-010.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/Gui.cpp
  - cpp/handheld/src/client/gui/Gui.h
depends_on: [PORT-CLIENT-007, PORT-CLIENT-009]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-010 · HUD 总装与消息队列

## 1. 目标

移植 `Gui::render` 的**绘制步骤顺序与条件**、`Gui::tick` 的状态更新，以及
`Gui::addMessage` 的按像素宽度折行与 30 条上限。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `render` 守卫（无 level/player 直接返回）与 `blitOffset=-90`、`ySlot` | ✅ |
| 步骤顺序：进度指示 → 血量/气泡（canHurt）→ 睡眠动画（sleepTimer>0）→ 工具栏 → 聊天 → 物品名 | ✅ |
| `tick`：overlay 计时/`itemNameOverlayTime`/消息 ticks/创造模式分支 | ✅ |
| `addMessage`：像素宽度折行、前插、30 条上限 | ✅ |
| 各子函数的实际几何（`renderProgressIndicator` 等） | ❌ 已分别成卡或后续卡 |

## 3. 行为规格（Spec）

    render：!level || !player → 返回；screenW/H = (int)(w*InvGuiScale)；blitOffset=-90；
      进度指示；ySlot = screenH-19；canHurt → 血量+气泡；sleepTimer>0 → 睡眠动画；
      工具栏；聊天（max=10, chatting=false）；物品名（非 RPI）
    tick：overlayMessageTime-- (若>0)；tickCount++；itemNameOverlayTime<2 时 +=1/20；消息 ticks++；
      非创造模式 → tickItemDrop
    addMessage：while width(s) > MAX：取最长可容纳前缀（i 从 1 递增，宽度<=MAX）递归加入，余下继续；
      插入到队首，ticks=0；超过 30 条 pop_back

**易错点**：折行的 `i` 上界是 `i < len && width(prefix[i+1]) <= MAX`；插入是**队首**；
`itemNameOverlayTime` 上限为 2（不是 1）。

## 4. 映射设计

- `GuiState`/`GuiMessage` + `hud_render_steps(HudFrameInput) -> Option<HudFrame>` + `gui_tick` + `add_message`
- 新增依赖：无（`TICKS_PER_SECOND` 复用 mc-core）；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组帧条件 + 3 次 tick + 折行 + 上限；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/gui_frame.json`：帧步骤/尺寸/偏移、tick 状态、折行结果、30 条上限全部一致 |
| 变异测试 | **10/10 捕获**（ySlot、blitOffset、漏 hearts、睡眠条件、守卫漏 level、tick 递减、itemName 速率、消息 ticks、折行边界、上限），`build/mutate_gui_frame.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 各子函数几何 | 实际绘制 | 步骤标记 | 已在别的卡对拍/或依赖未移植模块 |
| `tickItemDrop` | 掉落动画状态 | 仅返回是否调用 | 依赖 Inventory 渲染 |

## 8. 开放问题

- **OPEN-Q-1**：`renderProgressIndicator` 的触摸/非触摸几何。
