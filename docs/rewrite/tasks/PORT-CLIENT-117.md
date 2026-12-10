---
id: PORT-CLIENT-117
title: 玩家手持图标与行走摆动（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/player_anim.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_player_anim.rs
  - tests/golden/client/player_anim.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-117.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/entity/player/Player.cpp
depends_on: [PORT-CLIENT-116]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-117 · 玩家手持图标与行走摆动

## 1. 目标

移植 getItemInHandIcon 的弓拉弦图标阈值链、aiStep 的 bob/tilt 目标与插值。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 弓图标：`ticks>=18`→133、`>13`→117、`>0`→101、否则原图标 | ✅ |
| 前置：`useItem.id != 0 && item.id == bow` | ✅ |
| bob 目标：`sqrt(xd²+zd²)` clamp 0.1，非地面/死亡→0 | ✅ |
| tilt 目标：`atan(-yd·0.2)·15`，地面/死亡→0 | ✅ |
| 插值：bob×0.4、tilt×0.8 | ✅ |
| 实际模型摆动应用 | ❌ 依赖模型层 |

## 3. 行为规格（Spec）

    handIcon：若 useItem 活跃且是弓——
      ticks >= MAX_DRAW-2（18）→ 5+8·16；ticks > 2·MAX_DRAW/3（13）→ 5+7·16；ticks > 0 → 5+6·16
    bob = clamp(sqrt(xd²+zd²), 0, 0.1)；非地面或死亡 → 0
    tilt = atan(-yd·0.2)·15；地面或死亡 → 0
    bob += (tbob - bob)·0.4；tilt += (ttilt - tilt)·0.8

**易错点**：三个阈值是**严格降序**（>=18、>13、>0），判断顺序决定结果；
bob 的归零条件是**非地面**，tilt 的归零条件是**地面**——两者相反。

## 4. 映射设计

- MAX_DRAW_DURATION/BOW_ICON_* + hand_icon + WalkBob/walk_targets/walk_interpolate
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：9 组图标 + 6 组 bob/tilt 目标 + 1 组插值；
2. 变异测试：≥10 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/player_anim.json：16 组图标/摆动全部一致 |
| 变异测试 | **15/15 捕获**（MAXD、图标两处、满弓阈值两处、中档两处、起始判据、前置、bob 两处、tilt 三处、插值两处） |
| 关键发现 | 满弓阈值需 ticks=17 的用例；bob clamp 需 bob∈(0.1,0.2] 的用例 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 模型摆动 | ModelPart 旋转 | 未实现 | 依赖模型层 |

## 8. 开放问题

- **OPEN-Q-1**：bob/tilt 到实际模型手臂旋转的映射。
