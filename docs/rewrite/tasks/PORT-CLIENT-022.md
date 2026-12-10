---
id: PORT-CLIENT-022
title: 确认对话框与断线屏：布局/标题/取消回调/删除世界结果（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/confirm_screen.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_confirm.rs
  - tests/golden/gui/confirm.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-022.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/ConfirmScreen.cpp
  - cpp/handheld/src/client/gui/screens/ConfirmScreen.h
  - cpp/handheld/src/client/gui/screens/DisconnectionScreen.h
  - cpp/handheld/src/client/gui/screens/SelectWorldScreen.cpp
depends_on: [PORT-CLIENT-021]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-022 · 确认对话框与断线屏

## 1. 目标

移植 `ConfirmScreen`（两个构造器、按钮布局、两行居中标题、返回键与按钮回调）、
`DeleteWorldScreen`（删除/取消结果与标题文案）与 `DisconnectionScreen`（Ok 按钮、消息位置）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `ConfirmScreen::setupPositions`（120×24、`height/6+72`、±4） | ✅ |
| 标题绘制 `(width/2, 50)` 与 `(width/2, 70)` 的顶点 | ✅ |
| `buttonClicked` / `handleBackEvent` 的 postResult 语义 | ✅ |
| `DeleteWorldScreen` 的结果分支与标题文案 | ✅ |
| `DisconnectionScreen` 布局、消息位置、点击 | ✅ |
| 父屏 `confirmResult` 跳转、存档删除副作用 | ❌ 以返回值表达 |

## 3. 行为规格（Spec）

    Confirm：按钮 id 0/1；宽 120 高 24；yes.x = w/2-124、no.x = w/2+4、y = h/6+72；
      标题居中于 (w/2, 50) 与 (w/2, 70)；buttonClicked → postResult(id==0)；
      handleBackEvent：!isDown → postResult(false)
    DeleteWorld：标题1 固定、标题2 = "'<name>' will be lost forever!"；isOk → 删除并回到选择世界屏
    Disconnection：按钮 id 1 "Ok" 宽 128，x=(w-128)/2、y=h/2；消息 x=(w-文本宽)/2、y=h/2-32；点击 → 退出

**易错点**：按钮布局最终被覆盖为 120×24（触摸/桌面构造时的 66×26 只影响初值）；
`yesButton.x` 是 `w/2 - 120 - 4`（不是 `w/2-60-2`）。

## 4. 映射设计

- `ConfirmScreen`/`ConfirmButton`/`DeleteResult`/`DisconnectionScreen` + 两个自由函数
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：2 组确认布局 + 标题顶点 + 4 组回调 + 2 组删除结果/标题 + 断线 4 项；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/confirm.json`：布局、标题顶点、回调、删除结果、断线屏全部一致 |
| 变异测试 | **12/12 捕获**（按钮宽/y/x/取消 x、返回判定、结果反转、标题 y、删除结果/文案、断线宽/消息 y/点击），`build/mutate_confirm.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `parent->confirmResult` / `deleteLevel` | 真实跳转与 IO | 返回值枚举 | 父屏与存储层未移植 |

## 8. 开放问题

- **OPEN-Q-1**：`SelectWorldScreen` 主体（列表 + 新建/删除流程）。
