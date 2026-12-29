---
id: PORT-RENDER-028
title: getFlipDegrees 支持（Spider 死亡翻转 180°）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_render.rs
  - crates/mc-render/tests/spider_render.rs
  - docs/rewrite/tasks/PORT-RENDER-028.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/MobRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/SpiderRenderer.h
depends_on: [PORT-RENDER-018, PORT-RENDER-027]
equivalence: L1
estimate: 0.25d
---

# PORT-RENDER-028 · getFlipDegrees（Spider 180）

## 1. 目标

源 `MobRenderer::setupRotations`（`MobRenderer.cpp:146-156`）在死亡时 `glRotatef(fall * getFlipDegrees(mob), 0, 0, 1)`；
基类 `getFlipDegrees` = 90（`:178-180`），`SpiderRenderer` 覆写为 180（`SpiderRenderer.h:23-25`）。
Rust `render_mob_body` 目前硬编码 90，本卡按 renderer id 支持 180。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `EntityView.renderer_id == ER_SPIDER_RENDERER(13)` → 死亡翻转 180 | ✅ |
| 其余 renderer → 90（源基类默认） | ✅ |
| `SpiderRenderer::scale`（`getModelScale()` 恒 1.0） | 无需改动（恒等）；差异登记 |

## 3. 行为规格（Spec）

    flip_degrees(e) = if e.renderer_id == 13 { 180.0 } else { 90.0 }
    # 用于 render_mob_body 的死亡翻转：fall * flip_degrees

**易错点**：
- 只有死亡翻转角度不同，正常行走/受伤不变；
- `SpiderRenderer::scale` 源实现 `glScalef(getModelScale(), …)`，Spider 的 `getModelScale()` 恒 1.0 → 无效果。

## 4. 映射设计

- `entity_render.rs`：新增 `RENDERER_SPIDER` 常量 + `flip_degrees(e)` 辅助，`render_mob_body` 死亡翻转改用它；
- 无新依赖/unsafe。

## 5. 验收标准

1. renderer_id=13 死亡时 trace 的 Z 旋转角 = `sqrt(fall_base)*180`；
2. renderer_id=11（zombie）仍为 90；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-render/tests/spider_render.rs` **2/2**：`flip_degrees`（13→180，11→90）；死亡 trace 中 Z 旋转角 = `sqrt(0.72)*180`（蜘蛛）与 `*90`（zombie） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（269 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `scale(mob, a)` 虚调用 | SpiderRenderer 乘 `getModelScale()` | 不建模（Spider 恒 1.0 等价） | 该 hook 尚无其他渲染器覆写 |

## 8. 开放问题

- **OPEN-Q-1**：`getFlipDegrees` 是渲染器虚函数；Rust 以 `renderer_id` 判定（当前仅 Spider 覆写）。
