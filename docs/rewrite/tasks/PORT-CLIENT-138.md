---
id: PORT-CLIENT-138
title: 帧级鼠标转头接线 + 跨区块增量重建 + GPU 区块缓冲重排（输入不再触发全量重建）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/tests/s1_play.rs
  - docs/rewrite/tasks/PORT-CLIENT-138.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
  - cpp/handheld/src/client/Minecraft.cpp
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
depends_on: [PORT-CLIENT-025]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-138 · 帧级鼠标转头接线 + 跨区块增量重建

## 1. 目标

按源 `GameRenderer::render`（GameRenderer.cpp:124-151）在**每帧**累积鼠标增量并转头
`turn(deltaT * _rotXlast, ...)`，`GameRenderer::tick`（:738-764）在帧内最后一个 tick 把累积量折成
`_rotXlast = 0.4*pow(|rot|,1.2)/(1+maxTick)` 并清零；同时消除输入/跨区块导致的全量网格重建与 GPU 错位。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `Game.mouse_rot: FrameState` + `tick_frame_rotation(max_tick)` + `frame_rotation(a, allow_turn)` | ✅ |
| `PlayApp::update` 在 `ticks > 0` 时以 `(ticks-1)` 结算转头 | ✅ |
| `WindowApp::render_frame` 每帧调用 `frame_rotation(alpha, screen.is_none())` | ✅ |
| 输入（键/鼠标）不再置 `app.dirty`（只世界几何变化才全量重建） | ✅ |
| 跨区块：只保留视距内列并补建新列（`meshes.retain` + 缺列 `build_chunk_mesh`） | ✅ |
| `upload_meshes`：每帧按 `meshes` 距离序重排 `uploaded`（HashMap 索引一次） | ✅ |
| `s1_play::mouse_motion_turns_player` 改为走 `frame_rotation` 路径 | ✅ |
| 插值旧值（`x_old`/`xo`）同步 | ❌ 归 PORT-CLIENT-139 |
| `tick_local_controls` 残留鼠标转向 | ❌ 归 PORT-CLIENT-139 |

## 3. 行为规格（Spec）

    源 GameRenderer::render（:124-151）：每帧 mouseHandler.poll → xo=mouseDX*sens*4 → _rotX+=xo；
      deltaT = (_tick + a) - _lastTickT 钳 3；turn(deltaT*_rotXlast, deltaT*_rotYlast*yAxis)
    源 GameRenderer::tick（:754-764）：nTick==maxTick → _rotXlast = 0.4*pow(|_rotX|,1.2)/(1+maxTick)，清零
    源 Minecraft::update（:464-466）：for i in 0..toTick → tick(i, toTick-1)

**易错点**：
- `deltaT` 用 tick 单位（`tick + alpha`），不是秒；
- `rotation_last` 带 `pow(|rot|,1.2)` 加速曲线且保留符号；
- 帧内无 tick（`ticks==0`）时不结算 `rot_x_last`；
- `upload_meshes` 重排后 `uploaded[i]` 必须与 `meshes[i]` 一一对应（窗口剔除按数组下标）。

## 4. 映射设计

- `play.rs`：`Game.mouse_rot`、`frame_rotation`、`tick_frame_rotation`；`PlayApp::update` 结算；
  `moved_chunk` 分支增量重建；输入不再置 `dirty`；
- `play_window.rs`：`render_frame` 调 `frame_rotation`；`upload_meshes` 每帧重排；
- `tests/s1_play.rs`：鼠标转向测试改走帧级路径；
- 无新依赖、无 unsafe。

## 5. 验收标准

1. 鼠标增量在 `frame_rotation` 每帧累积并由 `tick_frame_rotation` 折算；`screen` 覆盖时不转头但消费增量；
2. 输入事件不触发全量网格重建；跨区块只补建新列；
3. `upload_meshes` 重排与 `meshes` 下标一致；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-client/tests/s1_play.rs::mouse_motion_turns_player`（走 frame_rotation）；`play::remote_mesh_tests::frame_rotation_skips_turn_while_screen_covers` |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（exit 0 全绿）/ `golden verify`（files=205）全绿（随 PORT-CLIENT-139 提交一并验证） |
| 说明 | 本卡改动在工作区中完成，随 PORT-CLIENT-139 提交 `f538be7` 一并落地 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 鼠标增量来源 | Win32 WM_MOUSEMOVE 绝对坐标差 | winit `DeviceEvent::MouseMotion`（raw input mickeys） | 平台层差异，数值量级接近 |

## 8. 开放问题

- 无。
