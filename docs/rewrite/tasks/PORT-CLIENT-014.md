---
id: PORT-CLIENT-014
title: 暂停菜单：按钮集合构造/布局/点击动作/可见性文案（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/pause_menu.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_pause_menu.rs
  - tests/golden/gui/pause_menu.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-014.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/PauseScreen.h
  - cpp/handheld/src/client/gui/screens/PauseScreen.cpp
  - cpp/handheld/src/client/gui/components/ImageButton.h
  - cpp/handheld/src/client/gui/components/ImageButton.cpp
depends_on: [PORT-CLIENT-013]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-014 · 暂停菜单

## 1. 目标

移植 `PauseScreen` 的可测逻辑：`init` 的按钮集合（触摸/非触摸、单机/服务器）、
`setupPositions` 布局、`buttonClicked` 动作映射、`tick` 的 `visibleTime` 与「服务器可见性」文案。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `init` 按钮集合与 `tabButtons` 过滤 | ✅ |
| `setupPositions`（含四个 160 宽按钮与三个 26×20 选项按钮） | ✅ |
| `buttonClicked` 五种动作 | ✅ |
| `updateServerVisibilityText` / 标题文字 | ✅ |
| `renderBackground`/`super::render` 与 OptionButton 贴图绘制 | ❌ 已由 CLIENT-003/004 与图标卡覆盖 |

## 3. 行为规格（Spec）

    init：按钮 id 1(Back to game)/2(Quit to title)/3(Quit and copy map)/4(Server visibility)；
      触摸用 TButton 66×26，非触摸 200×24；三个 OptionButton 26×20（ImageDef 39×31 × 0.666667 截断）；
      raknet 且 isServer → 追加 id4；raknet 且非服务器 → 追加 id3；无 raknet → 都不加；
      tabButtons = 排除 OptionButton 的全部按钮
    setupPositions：saveStep=0；yBase=16；非选项按钮宽度统一 160；
      id1.y=yBase+32、id2.y=yBase+64、id3/4.y=yBase+96，x 居中；
      OptionButton y=8，x 从 4 起，下一个 = 当前 + 4 + 宽度（4/34/64）
    buttonClicked：1→关屏、2→退出游戏、3→退出并本地保存、4→切换可见性、9999999→切换选项

**易错点**：三个 OptionButton 的 x 递推是 `+4+width`（宽度 26）；`tabButtons` 必须排除选项按钮。

## 4. 映射设计

- `PauseButton`/`PauseMenu`/`PauseClick`；`init`/`setup_positions`/`button_clicked`/`server_visibility_text`/`title_text`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组构造组合 + 布局 + 6 组点击 + 2 组文案 + 标题；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/pause_menu.json`：按钮集合/尺寸、布局坐标、动作、文案全部一致 |
| 变异测试 | **10/10 捕获**（触摸尺寸、选项尺寸、服务器 id、无 raknet、tab 过滤、y 间距、x 递推、退出动作、可见性动作、文案），`build/mutate_pause_menu.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `OptionButton` 贴图/`Options` 切换 | 实际状态 | id + 动作 | Options 系统未移植 |
| `leaveGame`/`setScreen` | 副作用 | 动作枚举 | 应用层未接线 |

## 8. 开放问题

- **OPEN-Q-1**：`OptionsScreen`/`SelectWorldScreen`。
