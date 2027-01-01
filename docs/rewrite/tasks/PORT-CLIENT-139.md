---
id: PORT-CLIENT-139
title: 相机/实体插值旧位置修复与重复鼠标转向移除（移动/旋转卡顿）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/mod.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - docs/rewrite/tasks/PORT-CLIENT-139.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/entity/Entity.cpp
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
  - cpp/handheld/src/client/Minecraft.cpp
depends_on: [PORT-CLIENT-025]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-139 · 相机/实体插值旧位置修复

## 1. 目标

实机报告：玩家移动、旋转非常卡顿。

根因（代码审查）：
1. 相机与实体渲染使用 `Entity::x_old/y_old/z_old` 作为帧插值起点（源 `xo/yo/zo`），
   但 `Entity::base_tick` 只更新了 `xo/yo/zo`，`x_old` 只在 `init/move_to/load` 写入 →
   相机每帧在「陈旧旧位置（出生点）」与当前位置之间插值，移动时画面来回跳。
2. 玩家的移动发生在 `Game::tick_local_controls`（先于 `level.tick_entities` 的玩家 `base_tick`），
   即使补上 `base_tick` 的旧值更新，也会被覆盖为移动后位置（插值失效）；
3. `tick_local_controls` 仍保留旧的鼠标转向路径（`turn(mouse_dx*sens)`），
   与每帧 `frame_rotation`（`turn(deltaT * rot_x_last)`，系数 `sens*4` + pow 加速）重复，
   鼠标事件落在 tick 边界时旋转量偶发按不同系数结算 → 旋转跳动。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `base_tick` 同步插值旧值（`x_old/y_old/z_old`） | ✅ |
| 玩家移动后的插值起点恢复为移动前位置 | ✅ |
| 删除 `tick_local_controls` 中重复的鼠标转向 | ✅ |
| 旋转结算（`frame_rotation`/`tick_frame_rotation`） | ❌ 不变（源语义） |
| 鼠标增量单位/灵敏度曲线 | ❌ 不变（源语义） |
| 帧率/渲染性能 | ❌ 实测 144fps，非本卡范围 |

## 3. 行为规格（Spec）

    源 Entity::baseTick（Entity.cpp:468-534）：xo = x; yo = y; zo = z; xRotO = xRot; yRotO = yRot;
    源 Minecraft::update：每帧 gameRenderer->render(a)；相机 = old + (new - old) * a
    源 Minecraft::tick：鼠标转头只在 GameRenderer::render（`turn(deltaT*_rotXlast)`），tick 不做

    Rust 修复后：
    base_tick 前位置记入 x_old/y_old/z_old（与 xo/yo/zo 同步）
    玩家 tick：prev = 移动前位置；移动；tick_entities(base_tick)；恢复 x_old = prev
    tick_local_controls 不再消费 mouse_dx（只由 frame_rotation 每帧消费）

**易错点**：
- `x_old` 与 `xo` 是两套字段：渲染用 `x_old`，`base_tick` 只更新 `xo`；两处需同步。
- 玩家移动顺序（`tick_local_controls` 先于 `tick_entities`）与源（`Mob::tick`: baseTick 先于 aiStep）相反。
- 删除转向段后 `mouse_dx` 仍由 `frame_rotation` 清零，行为与源一致。

## 4. 映射设计

- `crates/mc-world/src/entity/mod.rs`：`base_tick` 在 `xo/yo/zo` 后补 `x_old = x; y_old = y; z_old = z`；
- `crates/mc-client/src/play.rs`：`Game::tick` 记录玩家移动前位置，`tick_entities` 后恢复；
  删除 `tick_local_controls` 的鼠标转向段；
- 无新依赖、无 unsafe。

## 5. 验收标准

1. 单测：`Entity::base_tick` 后 `x_old` 等于 tick 前位置；
2. 单测：按住 W 的一 tick 后，玩家 `x_old` 等于移动前位置（相机插值起点正确）；
3. 单测：`mouse_dx` 设置后 `Game::tick` 不再改变 `y_rot`（只由 `frame_rotation` 消费）；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `cargo test -p mc-world base_tick_records_previous_position_for_interpolation` 1/1；`cargo test -p mc-client --lib player_tick_keeps_interpolation_origin_before_move` 1/1、`tick_does_not_consume_mouse_rotation` 1/1；mc-client lib 123/123 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（exit 0 全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 插值旧值字段 | 单一 `xOld` | `x_old` + `xo` 双字段，本卡同步维护 | 既有结构，避免大改 |

## 8. 开放问题

- 本卡提交 `f538be7` 同时收录了工作区中已完成但未提交的 PORT-CLIENT-138 改动（帧级鼠标转头接线 / 跨区块增量重建 / GPU 缓冲重排 / 输入不置全量脏），详见 `docs/rewrite/tasks/PORT-CLIENT-138.md`。

- 无。
