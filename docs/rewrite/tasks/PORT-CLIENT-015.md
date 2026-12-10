---
id: PORT-CLIENT-015
title: 死亡屏幕：等待期/按钮布局/死亡文案/背景渐变（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/death_screen.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_death_screen.rs
  - tests/golden/gui/death_screen.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-015.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/DeathScreen.h
  - cpp/handheld/src/client/gui/screens/DeathScreen.cpp
depends_on: [PORT-CLIENT-014, PORT-CLIENT-009]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-015 · 死亡屏幕

## 1. 目标

移植 `DeathScreen`：`WAIT_TICKS=30` 的等待期、按钮布局（左右分列）、
死亡文案（`glScale(2,2,2)` 下的居中文字）、背景渐变与点击动作。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `init` 两个按钮（触摸 66×26 / 桌面 200×24） | ✅ |
| `setupPositions`（`width/4`、`±10` 分列） | ✅ |
| `WAIT_TICKS` 可见性与点击守卫 | ✅ |
| 背景渐变 `0x60500000 → 0xa0803030` 顶点 | ✅ |
| 死亡文案局部顶点 + 2× 缩放因子 | ✅ |
| `glScale`/按钮实际绘制 | ❌ 由 CLIENT-004/003 覆盖；缩放仅记录因子 |

## 3. 行为规格（Spec）

    init：bRespawn(1, "Respawn!")、bTitle(2, "Main menu")
    setupPositions：两者 width = width/4；y = height/2；respawn.x = width/2 - w - 10；title.x = width/2 + 10
    tick：++_tick
    render：fillGradient(0,0,w,h,0x60500000,0xa0803030)；
      缩放 2 倍后 drawCenteredString("You died!", width/2/2, height/8, 0xffffff)；
      _tick >= 30 才绘制按钮
    buttonClicked：_tick < 30 直接返回；1→respawn+关屏；2→leaveGame

**易错点**：文案的 x 是 `width/2/2`（**两次除 2**，因为外层还有 2× 缩放）；
等待期对**绘制与点击**同时生效。

## 4. 映射设计

- `DeathScreen`/`DeathButton`/`DeathClick`；复用 `GuiComponent` 的渐变与居中文字
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：2 组布局 + 背景顶点 + 文案顶点/位置 + 3 组可见性 + 4 组点击；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/death_screen.json`：布局、渐变、文案、等待期、点击全部一致 |
| 变异测试 | **10/10 捕获**（等待期、按钮宽度、两侧 x、y 居中、文案 x、背景色、可见性、点击守卫、重生成判定），`build/mutate_death_screen.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `glPushMatrix/glScalef` | GL 矩阵 | 缩放因子记录 | 2D 后端未接线 |
| `player->respawn()`/`leaveGame` | 副作用 | 动作枚举 | 应用层未接线 |

## 8. 开放问题

- **OPEN-Q-1**：`SelectWorldScreen`/`OptionsScreen` 等其余屏幕。
