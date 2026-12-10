---
id: PORT-CLIENT-009
title: 应用主循环与屏幕栈：setScreen 调度/替换 + tick 步骤顺序（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/app.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_app.rs
  - tests/golden/client/app.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-009.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/Minecraft.h
  - cpp/handheld/src/client/Minecraft.cpp
depends_on: [PORT-CLIENT-008]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-009 · 应用主循环与屏幕栈

## 1. 目标

移植 `Minecraft` 的框架状态机：`setScreen` 的**延迟调度**语义、错误屏幕守卫、
空屏幕回退到开始菜单、`tickInput` 中屏幕分支对调度屏幕的消费，以及 `tick` 的**步骤顺序**
（含关卡生成中提前返回）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `setScreen` 全部分支（调度/忽略/替换/抓鼠标/保存） | ✅ |
| `tickInput` 的屏幕分支与调度消费 | ✅ |
| `tick` 的步骤顺序与提前返回 | ✅ |
| 输入事件、`updateEvents`、`Minecraft` 其余成员 | ❌ 后续卡 |

## 3. 行为规格（Spec）

    setScreen：screenMutex → 记录 scheduled 并返回（不立即替换）；
      target 为错误屏幕 → 忽略；target 为空且无 level → 用开始菜单；
      替换时 removed = 旧屏幕存在；init 尺寸 = (width*InvGuiScale, height*InvGuiScale)；
      save = 新屏幕 inGame && level 存在；目标为空 → grabMouse
    tickInput：有屏幕 → 置 mutex → updateEvents → 清 mutex → 若有 scheduled 则 setScreen 并清标志
    tick：死亡屏幕检查 → gameMode → input → gui → (生成中：提前返回) → level 生成信号 →
      gameRenderer → levelRenderer → level.tickEntities → level.tick → animateTick →
      textures → (nTick==maxTick 且非暂停且非「屏幕遮挡」时 textures.tick) → particles → screen.tick → 重置输入

**易错点**：`setScreen` 的调度分支**不**替换当前屏幕；消费发生在 `tickInput` 末尾；
`tick` 在关卡生成中**提前返回**，后续步骤全部跳过。

## 4. 映射设计

- `AppState` + `ScreenFlags{is_error,is_in_game,render_game_behind}` 抽象 Screen
- `SetScreenOutcome` 表达副作用（替换/调度/忽略）；`tick_steps` 返回步骤轨迹
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 次 setScreen + 2 次调度消费 + 8 组 tick 步骤；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/app.json`：setScreen 结果/状态、消费结果、tick 步骤序列全部一致 |
| 变异测试 | **10/10 捕获**（调度分支、错误屏幕、开始菜单条件、保存条件、removed、抓鼠标、初始宽高、生成提前返回、贴图 tick、animate 判玩家），`build/mutate_app.py` |
| 关键发现 | 需「无 level + 游戏内屏幕」用例才能覆盖 save 的 level 判定；消费用例须在**已有屏幕**时测 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 输入/事件/渲染调用 | 实际执行 | 轨迹化 | 渲染与输入后端未接线 |
| 关卡生成线程 | 线程 | 布尔状态 | 线程模型后续卡 |

## 8. 开放问题

- **OPEN-Q-1**：`Level`/`GameMode`/`Player` 的实际 tick 接线。
