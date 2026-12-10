---
id: PORT-CLIENT-031
title: 选项存取与开关按钮：set/toggle/getter + OptionButton 切换（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/options.rs
  - crates/mc-client/src/option_button.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_option_io.rs
  - tests/golden/client/option_io.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-031.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/Options.h
  - cpp/handheld/src/client/gui/components/ImageButton.cpp
depends_on: [PORT-CLIENT-019, PORT-CLIENT-014]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-031 · 选项存取与开关按钮

## 1. 目标

补齐 `Options` 的读写接口（`set(float/int)`、`toggle`、`getIntValue`/`getProgressValue`/`getBooleanValue`），
并移植 `OptionButton` 的浮点/布尔切换与贴图第二帧状态。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `set(float)`：仅 MUSIC/SOUND/SENSITIVITY/PIXELS_PER_MILLIMETER | ✅ |
| `set(int)`：仅 DIFFICULTY | ✅ |
| `toggle(index, dir)`：16 个分支（含 `&3` 掩码） | ✅ |
| 三个 getter 的分支集合 | ✅ |
| `OptionButton::toggle/updateImage/isSecondImage` | ✅ |
| 存档回写 `save()`、通知 `notifyOptionUpdate` | ❌ 无对象系统，返回 bool 表达是否命中 |

## 3. 行为规格（Spec）

    set(float)：0→music、1→sound、3→sensitivity、19→pixelsPerMillimeter，其余返回 false
    set(int)：仅 8→difficulty
    toggle：2/5/6/7/9/10/12/13/14/15/16/17/18 取反；4→(v+dir)&3；11→(g+dir)&3；8→(d+dir)&3；其余 false
    getIntValue：仅 8→difficulty；getProgressValue：0/1/3/19；getBooleanValue：2/5/6/7/10/12/13/14/15/16/17/18
    OptionButton：浮点用 |current-on| < 0.01 判“开”，切到 off/on；布尔走 toggle(index,1)；
      随后 updateImage 重新读取并更新 secondImage

**易错点**：`getBooleanValue` 分支**不含** GRAPHICS(9)，`toggle` 才含；
默认配置下 `useTouchScreen = !supportNonTouchScreen`（支持桌面时为 false）。

## 4. 映射设计

- `Options` 增补方法与 `OptionButton` 结构
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：20 组 getter + 16 组 toggle 两次回归 + 4 组 set_float 往返 + 2 组 set_int + 未知 toggle + 浮点/布尔按钮序列；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/option_io.json`：getter 矩阵、toggle 回归、set 往返、按钮序列全部一致 |
| 变异测试 | **12/12 捕获**（set_float 漏项、set_int 索引、两种掩码、困难度未掩码、未知返回、两处 getter 漏项、浮点阈值/刷新、布尔刷新、未写回），`build/mutate_option_io.py` |
| 关键发现 | 生成器初期把 `useTouchScreen` 与 `bobView` 默认值写错，被对拍纠正（正是本卡价值） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `notifyOptionUpdate`/`save` | 副作用 | 省略 | 无对象系统/存档层 |

## 8. 开放问题

- **OPEN-Q-1**：容器屏装配（Armor/Chest/Furnace）。
