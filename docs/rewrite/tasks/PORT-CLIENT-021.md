---
id: PORT-CLIENT-021
title: 选项屏幕：头部/关闭/分类按钮装配 + 两级布局 + 分类选择（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/options_screen.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_options_screen.rs
  - tests/golden/gui/options_screen.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-021.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/OptionsScreen.cpp
  - cpp/handheld/src/client/gui/components/OptionsPane.cpp
  - cpp/handheld/src/client/gui/components/GuiElementContainer.h
depends_on: [PORT-CLIENT-020]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-021 · 选项屏幕

## 1. 目标

移植 `OptionsScreen` 的装配与两级布局：头部（THeader）/关闭（ImageButton 34×26）/
四个分类按钮（id 2..5）、`setupPositions` 的坐标链、`selectCategory` 的选中状态与当前面板，
以及 `OptionsPane` 的「先按**布局前**分组高度累加、再让分组各自布局」顺序。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `init` 的按钮集合与尺寸 | ✅ |
| `setupPositions` 全部坐标 | ✅ |
| `selectCategory` 与 `currentOptionPane` | ✅ |
| `buttonClicked`（关闭 / 分类 / 其它） | ✅ |
| `OptionsPane::setupPositions` 的顺序语义 | ✅ |
| 面板滚动、按钮贴图绘制、`OptionsScreen::render` | ❌ 由 CLIENT-003/004 与后续卡覆盖 |

## 3. 行为规格（Spec）

    装配：header(0, 66×26)、close(1, 34×26)、分类(2..5, 66×26)；buttons 顺序 header, close, 四个分类；
      panes = 4；仅 pane0 有 1 个分组、分组内 1 个 100×20 滑条
    布局：close.x = w - 34、y=0；分类 x=0、y=(i+1)*close.h；header.x=0,y=0,w=w-34,h=close.h；
      面板 x = 分类宽、y = header.h、width = w - 分类宽
    面板：currentHeight = y+1；逐组 width=面板宽、y=currentHeight、x=面板x；
      `currentHeight += 组当前高度 + 1`；面板高 = currentHeight；**之后**才让各组布局
    选择：selected = (i == index)；index < 面板数时更新当前面板

**易错点**：面板高度用的是分组**布局前**的高度（分组在 `createProgressSlider` 里已自排过一次）；
分类点击的索引是 `id - 2`（首个分类 id 为 2）。

## 4. 映射设计

- `OptionsScreen`/`OptionsPane`/`ScreenButton`/`OptionsClick`；复用 CLIENT-020 的 `OptionsGroup/OptionsItem`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：装配串 + 2 组布局（含面板/分组/行几何） + 3 组选择 + 5 组点击；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/options_screen.json`：装配、布局细节、选中掩码、点击动作全部一致 |
| 变异测试 | **10/10 捕获**（关闭 x、分类起始高度、头部宽度、面板 x/宽、选择掩码、关闭判定、分类偏移、面板起始 y、行距），`build/mutate_options_screen.py` |
| 关键发现 | 面板高度依赖分组**布局前**的高度（两级 setup 顺序陷阱）；分类索引 = id-2 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| I18n 标签与贴图 | `I18n::get`/`gui/touchgui.png` | 只保留几何 | 文本系统后续卡 |
| 面板滚动 | 无（本版本仅 4 个面板无滚动） | 一致 | 源亦无滚动 |

## 8. 开放问题

- **OPEN-Q-1**：`SelectWorldScreen` 与容器屏（Chest/Furnace/Armor）。
