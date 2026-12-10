---
id: PORT-CLIENT-040
title: 帧末速度与雾距插值（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/frame_tick.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_frame_tick.rs
  - tests/golden/client/frame_tick.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-040.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
depends_on: [PORT-CLIENT-013]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-040 · 帧末速度与雾距插值

## 1. 目标

移植 `GameRenderer::tick` 的 `_rotXlast/_rotYlast`（`0.4*pow(|rot|,1.2)*tickMult` 保留符号），
以及 `fogBr`/`thirdDistance`/`thirdRotation`/`thirdTilt` 等的旧值保存与雾目标插值。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `rotation_last`：`0.4*pow(|rot|,1.2)/(1+maxTick)` 保留符号 | ✅ |
| `fog_target`：`brr*(1-whiteness)+whiteness`，`whiteness=(3-viewDistance)/3` | ✅ |
| `lerp_fog`：`current+(target-current)*0.1` | ✅ |
| `save_prev`：六个旧值字段保存 | ✅ |
| 世界亮度查询、`itemInHandRenderer`、实体插值 | ❌ 依赖世界/后端 |

## 3. 行为规格（Spec）

    tickMult = 1/(1+maxTick)；v = 0.4*pow(|rot|,1.2)*tickMult；rot<0 → v=-v
    whiteness = (3-viewDistance)/3；fogTarget = brr*(1-whiteness)+whiteness；fogBr += (target-fogBr)*0.1
    save_prev：保存 fogBr/thirdDistance/thirdRotation/thirdTilt/fovOffset/cameraRoll 的旧值

**易错点**：`pow` 用 `abs(rot)`（负 rot 先取绝对值，再保留符号）；
`tickMult` 分母是 `1+maxTick`；雾插值系数是 `0.1`（目标为首次帧时从 `fogBr` 靠近）。

## 4. 映射设计

- `rotation_last` + `fog_target` + `lerp_fog` + `TickFogState`（save_prev/tick_fog）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：旋转末速 5 组 + 雾 4 组 + 保存 1 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/frame_tick.json`：旋转末速（含负值）、雾目标/插值、旧值保存全部一致 |
| 变异测试 | **8/8 捕获**（tickMult、系数、指数、符号保留、雾插值系数、whiteness、save_prev 两处），`build/mutate_frame_tick.py` |
| 关键发现 | Rust `powf(1.2)` 与 C++ `std::pow(.,1.2)` 在 f32 位串级别一致（本环境已验证），解决此前 OPEN-Q-1 的跨平台 pow 顾虑 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 世界亮度/雾色 | `Level::getBrightness` | 参数传入 | Level 未移植 |

## 8. 开放问题

- **OPEN-Q-1（已关闭）**：`pow` 跨平台位串一致性已验证（`powf`/`std::pow` 同结果）。
