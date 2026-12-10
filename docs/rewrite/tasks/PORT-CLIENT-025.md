---
id: PORT-CLIENT-025
title: 输入事件分发：滚轮切槽 / 左键点击 / 键位与数字键（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/input_dispatch.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_input.rs
  - tests/golden/client/input.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-025.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/Minecraft.cpp
depends_on: [PORT-CLIENT-018]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-025 · 输入事件分发

## 1. 目标

移植 `Minecraft::tickInput` 的桌面输入分发：鼠标左键 → GUI 点击、滚轮 → 物品栏切槽、
键盘 → `player->setKey` + `gui.handleKeyPressed` + 数字键选槽，以及 F/T/O/L/B/P/U/G/Y 调试键效果。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 滚轮切槽 `(selected - dy + n) % n` | ✅ |
| 左键 GUI 点击（`allowGuiClicks` 分支） | ✅ |
| 键盘 setKey/handleKeyPressed、数字键 1..9 选槽 | ✅ |
| F/T/O/L/B/P/U/G/Y 与键码 108 | ✅ |
| 触摸分支、Win32 网络包（AdventureSettings/SetSpawn）、Z 生成实体（随机） | ❌ 平台强相关/非确定 |
| `useMouseForDigging` 分支 | ❌ 源中已注释 |

## 3. 行为规格（Spec）

    滚轮：numSlots = gui.slots - 1；slot = (selected - dy + numSlots) % numSlots；更新 selected
    左键按下 → GuiClick(x, y)
    键盘：每个事件先 SetKey(key, pressed)；仅按下派发 GuiKeyPressed 与后续效果：
      '1'..'9' → slot = digit-1，需 0 <= slot < numSlots-1；
      F → 切换飞行并同步 noPhysics；T → 第三人称；O → 环境光遮蔽；L → 视距 (v+1)%4；
      U → 重置图形 + 治疗 100；B 或 108 → 切换创造；P → 时间 +1000；G → 盔甲屏；Y → 重载纹理 + 血量设为 2

**易错点**：数字键上界是 `numSlots - 1`（第 9 格不可选）；`108` 与 `B` 等价；
F 必须**同步** `noPhysics`，Y 是**直接设为 2**（不是减 2）。

## 4. 映射设计

- `dispatch_mouse` / `dispatch_keys` + `InputAction` / `InputState`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：5 组滚轮 + 3 组点击 + 12 个按键事件 + 抬起键；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/input.json`：切槽值、点击坐标、按键动作序列与状态全部一致 |
| 变异测试 | **11/11 捕获**（滚轮符号/槽数、点击坐标、数字键槽/上界、noPhysics、视距取模、108 键、Y 血量、U 重置、抬起键），`build/mutate_input.py` |
| 关键发现 | 数字键上界、`noPhysics` 同步、108 键三处需要**专门用例**才能覆盖 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 触摸/多点触控 | `Multitouch` 分支 | 未实现 | 触摸后端未移植 |
| Win32 组合键与网络包 | 直接发包 | 未实现 | 网络层已有独立卡 |
| Z 生成随机生物 | 随机 | 未实现 | 非确定 |

## 8. 开放问题

- **OPEN-Q-1**：触摸输入与 `useMouseForDigging` 挖掘/放置链路。
