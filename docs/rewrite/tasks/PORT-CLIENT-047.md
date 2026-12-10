---
id: PORT-CLIENT-047
title: FOV 修改器：飞行/行走/拉弓缩放（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/fov_modifier.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_fov_modifier.rs
  - tests/golden/client/fov_modifier.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-047.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/player/LocalPlayer.cpp
  - cpp/handheld/src/world/item/BowItem.h
  - cpp/handheld/src/world/entity/player/Player.cpp
depends_on: [PORT-CLIENT-040]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-047 · FOV 修改器

## 1. 目标

移植 `LocalPlayer::getFieldOfViewModifier`：飞行×1.1、行走速度缩放、拉弓缩放。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 飞行 → ×1.1 | ✅ |
| 行走：`(walkSpeed*mod/DEFAULT_WALK_SPEED+1)/2` | ✅ |
| 拉弓：`ticks/MAX_DRAW_DURATION` 截断与平方 | ✅ |
| 玩家状态读取、`getWalkingSpeedModifier` | ❌ 依赖 Player 未移植 |

## 3. 行为规格（Spec）

    targetFov = 1.0；飞行则 ×1.1；×((walkSpeed*mod/0.1+1)/2)；
    拉弓：scale = ticks/20；scale>1 → 1；否则 scale²；× (1 - scale*0.15)

**易错点**：`DEFAULT_WALK_SPEED=0.1`，`MAX_DRAW_DURATION=20`；
拉弓 `scale>1` 截断为 1，`<=1` 则**平方**（0.5→0.25）。

## 4. 映射设计

- `fov_modifier` + 两个常量
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组 FOV（飞行/行走/速度效果/拉弓半程/满程）；
2. 变异测试：≥4 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/fov_modifier.json`：飞行、行走、拉弓缩放全部一致 |
| 变异测试 | **5/5 捕获**（飞行系数、飞行条件、行走公式、拉弓截断、拉弓系数），`build/mutate_fov_modifier.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `getWalkingSpeedModifier` | 速度效果 | 输入参数 | Player 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：玩家速度效果与移动逻辑（LocalPlayer 未移植）。
