---
id: PORT-CLIENT-017
title: 小型屏幕组：InBedScreen / ProgressScreen / ChatScreen（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/small_screens.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_small_screens.rs
  - tests/golden/gui/small_screens.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-017.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/InBedScreen.cpp
  - cpp/handheld/src/client/gui/screens/ProgressScreen.cpp
  - cpp/handheld/src/client/gui/screens/ChatScreen.cpp
depends_on: [PORT-CLIENT-016]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-017 · 小型屏幕组

## 1. 目标

一次移植三个小巧但完整的屏幕：`InBedScreen`（起床按钮）、`ProgressScreen`（加载进度条
+ 转圈指示 + 10 秒断线）、`ChatScreen`（对话框结果 → 聊天消息）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| InBed：按钮尺寸/位置与点击 | ✅ |
| Progress：泥土背景、进度条几何、标题/状态文字位置、转圈字符 | ✅ |
| Progress：`tick` 的 200 tick 断线判定 | ✅ |
| Chat：状态 -1/0/1 的结果与外发消息 | ✅ |
| `sleepMs(50)` / `createUserInput` / 对话框 UI | ❌ 平台副作用 |

## 3. 行为规格（Spec）

    InBed：width = w/2；height = (int)(h*0.2)；y = h - (int)(height*1.5)；x = w/2 - width/2
    Progress：levelGenerated → 关屏；否则泥土平铺（32px）、
      进度条 (100×2) 于 (w/2-50, h/2+16)，先 0x808080 后 0x80ff80（宽 = percentage）；
      标题 y = h/2-4-16、状态 y = h/2-4+8；statusId==0 时转圈字符 = (int)(5.5*t)%4 于 status 右侧 +6
    Progress.tick：ticks == 200 且 statusId == 0 → 断线屏
    Chat：status <= -1 → 空闲；否则关屏；status==1 且首行非空 → 加入聊天

**易错点**：进度条前景宽度等于 `percentage` 而非按比例；转圈用 `% 4`；
聊天只有 `status == 1` 才取输入，且首行必须非空。

## 4. 映射设计

- `InBedScreen`/`ProgressScreen`/`chat_render` + `ProgressFrame`（含步骤、顶点、文字坐标、转圈）
- 新增依赖：无（复用 mc-core 常量与 hud::add_message）；unsafe：无

## 5. 验收标准

1. golden 对拍：2 组 InBed 布局 + 2 组点击 + 4 组进度帧 + 泥土/进度条顶点 + 4 组 tick + 4 组聊天；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/small_screens.json`：布局、帧结构、顶点、tick、聊天全部一致 |
| 变异测试 | **10/10 捕获**（InBed 高度/y/宽度、tick 阈值、进度条宽度/颜色、标题 y、转圈取模/条件、空串判定），`build/mutate_small_screens.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `sleepMs`/对话框/`setScreen` | 平台副作用 | 省略/枚举 | 平台层未移植 |

## 8. 开放问题

- **OPEN-Q-1**：`SelectWorldScreen`/`OptionsScreen`。
