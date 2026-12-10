---
id: PORT-CLIENT-003
title: 屏幕基座：drawString/drawCenteredString + Screen 背景与坐标（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/gui2d.rs
  - crates/mc-client/src/screen.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_screen.rs
  - tests/golden/gui/screen.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-003.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/GuiComponent.cpp
  - cpp/handheld/src/client/gui/Screen.h
  - cpp/handheld/src/client/gui/Screen.cpp
depends_on: [PORT-CLIENT-001, PORT-CLIENT-002]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-003 · 屏幕基座

## 1. 目标

连接 GUI 底座与字体：`GuiComponent::drawString/drawCenteredString`（阴影文字），
以及 `Screen` 的 `renderBackground` / `renderDirtBackground` / `toGUICoordinate`。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `drawString` / `drawCenteredString`（`GuiComponent.cpp:10-21`） | ✅ |
| `renderBackground(vo)` 两分支（`Screen.cpp:100-110`） | ✅ |
| `renderDirtBackground(vo)` 32 像素平铺（`:112-128`） | ✅ |
| `toGUICoordinate`（`:243-246`） | ✅ |
| 按钮/输入事件、Screen 栈、`Minecraft` 状态 | ❌ 后续卡（`minecraft` 未移植） |

## 3. 行为规格（Spec）

    drawString：font->drawShadow(str, x, y, color)
    drawCenteredString：font->drawShadow(str, x - width(str)/2, y - height(str)/2, color)
      （width/height 为 int，除法截断；**单行字符串 height 为 0**）
    renderBackground(vo)：levelGenerated ? fillGradient(0,0,w,h, 0xc0101010, 0xd0101010)
                                          : renderDirtBackground(vo)
    renderDirtBackground(vo)：s=32；color(0x404040)；
      四个顶点 (0,h),(w,h),(w,0),(0,0)，UV = (0|w)/s, (0|h)/s + vo
    toGUICoordinate：x*width/minecraftWidth，y*height/minecraftHeight - 1

**易错点**：居中用**整数除法**；泥土背景的 v 坐标加 `vo` 滚动；坐标换算的 `-1`。

## 4. 映射设计

- `Screen { width, height, level_generated, mc_width, mc_height }`（Minecraft 状态作为输入）
- `GuiComponent::draw_string/draw_centered_string` 返回顶点（复用 Font::draw_shadow_slow）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：drawString、单行/多行居中、渐变背景、泥土背景、坐标换算；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/screen.json`：5 组顶点逐位 + 2 组状态值一致 |
| 变异测试 | **8/8 捕获**（居中半宽、居中方向、泥土漏 vo、泥土颜色、坐标 -1、坐标尺寸、背景分支、drawString 偏移），`build/mutate_screen.py` |
| 关键发现 | 单行字符串 `height()==0`，居中 y 不变——需**多行用例**才能覆盖居中方向变异 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `minecraft->isLevelGenerated()`/尺寸 | 读 Minecraft | 输入字段 | Minecraft 未移植 |
| 纹理绑定 | `loadAndBindTexture` | 略 | 后端卡 |

## 8. 开放问题

- **OPEN-Q-1**：Button/TextBox 组件与事件分发（依赖输入层）。
