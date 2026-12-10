---
id: PORT-CLIENT-012
title: 屏幕工厂：ScreenChooser 映射 + 与 setScreen 接线（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/screens.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_screen_chooser.rs
  - tests/golden/gui/screen_chooser.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-012.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/ScreenChooser.h
  - cpp/handheld/src/client/gui/screens/ScreenChooser.cpp
  - cpp/handheld/src/client/gui/screens/StartMenuScreen.cpp
  - cpp/handheld/src/client/gui/screens/SelectWorldScreen.cpp
  - cpp/handheld/src/client/gui/screens/JoinGameScreen.cpp
depends_on: [PORT-CLIENT-009]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-012 · 屏幕工厂

## 1. 目标

移植 `ScreenChooser`：`ScreenId` 枚举、按触摸屏开关的具体屏幕映射，以及
`setScreen(id)` 与 PORT-CLIENT-009 `AppState::set_screen` 的接线；同时固化各屏幕的框架标志
（`isInGameScreen`/`renderGameBehind`/`isErrorScreen`）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `ScreenId` 7 个枚举值 | ✅ |
| 触摸/非触摸 12 条映射（含 NONE→空） | ✅ |
| 各 ScreenKind 的框架标志 | ✅ |
| `chooser_set_screen` → `AppState::set_screen` | ✅ |
| 各屏幕的实际内容（按钮/渲染/生命周期回调） | ❌ 后续卡逐个移植 |

## 3. 行为规格（Spec）

    createScreen：触摸 → Touch::StartMenu/SelectWorld/JoinGame + Pause(bool) + Touch::IngameBlockSelection；
      非触摸 → 同名非 Touch 版本；NONE/default → NULL
    setScreen：createScreen 后交给 Minecraft::setScreen（空屏幕会走开始菜单回退）
    标志：StartMenu/JoinGame → isInGame=false；SelectWorld/Pause/BlockSelection → isInGame=true；
      全部 renderGameBehind=true、isErrorScreen=false

**易错点**：`SelectWorldScreen::isInGameScreen()` 返回 **true**（与直觉相反，影响 saveLevelData）；
`SCREEN_NONE` 在**无关卡**时会回退到开始菜单，在**有卡**时则为空屏幕（抓鼠标）。

## 4. 映射设计

- `ScreenId`/`ScreenKind` 枚举 + `flags()` + `name()`；`create_screen`/`chooser_set_screen`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：14 条工厂映射 + 10 组标志 + 6 次 setScreen 接线；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/screen_chooser.json`：工厂名、标志、接线结果全部一致 |
| 变异测试 | **10/10 捕获**（触摸暂停/选世界/方块选择/开始/加入、PausePrev、三种 in_game、NONE 置空），`build/mutate_screen_chooser.py` |
| 关键发现 | NONE 变异需「**有 level** + NONE」用例才可观测（无关卡时两者都回退开始菜单） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `new XxxScreen()` 构造与 `init` | 真实对象 | 枚举 + flags | 屏幕内容未移植 |

## 8. 开放问题

- **OPEN-Q-1**：具体 Screen（StartMenu/Pause/SelectWorld…）的按钮布局与渲染。
