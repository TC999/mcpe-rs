---
id: PORT-CLIENT-140
title: HUD 快捷栏位置修正（hud_batches 使用实际窗口尺寸的 HudLayout）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-CLIENT-140.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/Gui.cpp
depends_on: [PORT-CLIENT-025]
equivalence: L1
estimate: 0.25d
---

# PORT-CLIENT-140 · HUD 快捷栏位置修正

## 1. 目标

实机截图：快捷栏浮在窗口中部（未贴底）。

根因：`PlayApp::hud_batches(width, height)` 传 `HudLayout::default()`（`mc_width=640, mc_height=480`）给
`build_hud`；`toolbar_base`（源 `Gui::renderToolBar` → `getSlotPos`）与槽内物品/选中框都按该 layout 的
`mc_width/mc_height` 计算，与实际窗口尺寸无关 → 快捷栏位置停在 640×480 的默认位置。
（准星/红心用 `HudInput::screen_size()` 实际尺寸，位置正确；只有快捷栏相关用 layout。）

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `hud_batches` 按传入物理尺寸构造 `HudLayout` 并传给 `build_hud` | ✅ |
| 准星 / 红心 / 气泡 / 消息 / 物品名 / vignette | ❌ 不变（已用实际尺寸） |
| 窗口尺寸变化（resize）联动 | ✅（下一帧重新算） |

## 3. 行为规格（Spec）

    源 Gui::render（Gui.cpp:70-71）：screenWidth = (int)(width*InvGuiScale); screenHeight = (int)(height*InvGuiScale)
    源 Gui::getSlotPos（Gui.cpp:160-166）：(screenWidth/2 - numSlots*10 + slot*20, screenHeight - 22)
    源 Gui::renderToolBar（Gui.cpp:710-721）：toolbar_base = getSlotPos(0)

    Rust：HudLayout { num_slots: 9, mc_width: width, mc_height: height,
                      inv_gui_scale: 1/3, gui_scale: 3 }

**易错点**：
- `HudLayout::default()` 是 640×480 的测试默认值，窗口路径必须用真实 `width/height`；
- `inv_gui_scale` 与 `HudInput.inv_gui_scale` 必须一致（1/3），`gui_scale = 1/inv_gui_scale = 3`；
- 窗口 `renderer.width/height` 是物理像素（源 `minecraft->width/height`）。

## 4. 映射设计

- `crates/mc-client/src/play.rs::hud_batches`：构造真实 `HudLayout` 传给 `build_hud`；
- 无新依赖、无 unsafe。

## 5. 验收标准

1. `hud_batches(1536, 864)` 的 GUI 批次（快捷栏）顶点 y 最大值 ≈ 288（GUI 坐标 = 864/3），不再停在 160；
2. `hud_batches(1024, 640)` 的快捷栏 y 底部 ≈ 213（GUI 坐标 = 640/3 取整），x 居中于 1024/3；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `cargo test -p mc-client --lib hud_toolbar_uses_actual_window_size` 1/1（1536×864 → 底边 288；1024×640 → 底边 213）；mc-client lib 124/124 |
| 实机 | 构建运行加载存档截图：快捷栏贴窗口底部居中（`build/run_obs/hud_fix.png`） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（exit 0 全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 无 | | | |

## 8. 开放问题

- 无。
