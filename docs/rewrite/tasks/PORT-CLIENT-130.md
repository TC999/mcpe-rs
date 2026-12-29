---
id: PORT-CLIENT-130
title: 受伤/死亡 overlay 批次接入窗口绘制（pipeline.overlay）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_batch.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/tests/entity_batch.rs
  - docs/rewrite/tasks/PORT-CLIENT-130.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/MobRenderer.cpp
depends_on: [PORT-RENDER-025, PORT-CLIENT-127, PORT-CLIENT-129]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-130 · 受伤/死亡 overlay 接入窗口绘制

## 1. 目标

`EntityBatch` 区分正常/overlay 顶点；受伤/死亡的 mob 额外产出 overlay 批次；
窗口用 `RenderPipeline::overlay`（`GL_EQUAL` 深度 + `SRC_ALPHA/ONE_MINUS_SRC_ALPHA`）绘制。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `EntityBatch.overlay: bool` 字段 | ✅ |
| mob 受伤/死亡时产出 overlay 批次（复用 `Dispatcher::bake_overlay`） | ✅ |
| 窗口按 `overlay` 字段选 `pipeline.overlay` | ✅ |
| overlay 批次排在所有正常批次之后 | ✅ |
| 护甲层 overlay | ❌ 护甲层未建模 |

## 3. 行为规格（Spec）

    build_mob_batches:
      needs_overlay = hurt_time > 0 || death_time > 0
      if needs_overlay: bake_overlay → all，前半 normal、后半 overlay
      push normal(overlay=false); push overlay(overlay=true)
    Push batch 按 (texture, overlay) 分组
    PlayApp::entity_batches: normal 批次在前（mob + special），overlay 批次在末尾
    play_window: batch.overlay → pipeline.overlay else pipeline.alpha_test

**易错点**：
- `bake_overlay` 的输出 = 正常一遍 + overlay 一遍（顶点数相同），必须等分；
- overlay 管线 `depth_write=false`，不写深度，只与已写深度比较；
- overlay 批次必须在正常批次**之后**绘制。

## 4. 映射设计

- `EntityBatch` 新增 `pub overlay: bool`；
- `build_mob_batches` 复用 `Dispatcher::bake_overlay`；
- `play_window` 选管线；
- 无新依赖/unsafe。

## 5. 验收标准

1. 受伤 mob 产出 normal + overlay 两批（overlay 批 `overlay=true`）；
2. 未受伤 mob 只产出 normal 批；
3. overlay 批次位置在所有正常批次之后；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-client/tests/entity_batch.rs` **12/12**（新增 2 项）：受伤 mob 产出 normal（216 顶点）+ overlay（216 顶点）两批且 overlay 在正常批次之后；未受伤只有正常批次 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（267 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 护甲层 overlay | 受伤时也重绘护甲 | 不画 | 护甲层未建模 |

## 8. 开放问题

- **OPEN-Q-1**：overlay 批次按纹理合并，可能与源逐实体紧邻绘制次序不同（同纹理合并已有 127 差异）。
